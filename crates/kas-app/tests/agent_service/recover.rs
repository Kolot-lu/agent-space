use super::*;
use kas_app::ProjectScope;

#[tokio::test]
async fn recover_after_crash_stops_running_keeps_session() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let seeded = seed_agent(
        &fx,
        project.id(),
        "runner",
        AgentStatus::Running,
        Some("sess-crash-1"),
    )
    .await;
    let session_before = seeded.session_id().cloned();
    assert!(session_before.is_some());
    let service = agents(&fx);
    let recovered = service.recover_after_crash().await.unwrap();
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].id(), seeded.id());
    assert_eq!(recovered[0].status(), &AgentStatus::Stopped);
    assert_eq!(recovered[0].session_id(), session_before.as_ref());
    let loaded = service.get(ProjectScope::Owner, seeded.id()).await.unwrap();
    assert_eq!(loaded.status(), &AgentStatus::Stopped);
    assert_eq!(loaded.session_id(), session_before.as_ref());
}

#[tokio::test]
async fn recover_after_crash_puts_idle_to_sleep_and_leaves_stopped() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let idle = seed_agent(
        &fx,
        project.id(),
        "idle-one",
        AgentStatus::Idle,
        Some("sess-idle"),
    )
    .await;
    let stopped = seed_agent(
        &fx,
        project.id(),
        "stopped-one",
        AgentStatus::Stopped,
        Some("sess-stopped"),
    )
    .await;
    let service = agents(&fx);
    let recovered = service.recover_after_crash().await.unwrap();
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].id(), idle.id());
    let slept = service.get(ProjectScope::Owner, idle.id()).await.unwrap();
    assert_eq!(slept.status(), &AgentStatus::Asleep);
    assert_eq!(slept.session_id(), idle.session_id());
    let events = fx.deps.event_log.tail(idle.id(), 0, 50).await.unwrap();
    assert!(events.iter().any(|e| matches!(
        e.kind,
        kas_domain::AgentEventKind::SessionClosed {
            reason: kas_domain::SleepReason::DaemonRestart
        }
    )));
    assert_eq!(
        service
            .get(ProjectScope::Owner, stopped.id())
            .await
            .unwrap()
            .status(),
        &AgentStatus::Stopped
    );
}

#[tokio::test]
async fn recover_after_crash_stops_starting() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let seeded = seed_agent(&fx, project.id(), "starting", AgentStatus::Starting, None).await;
    let service = agents(&fx);
    let recovered = service.recover_after_crash().await.unwrap();
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].status(), &AgentStatus::Stopped);
    assert_eq!(
        service
            .get(ProjectScope::Owner, seeded.id())
            .await
            .unwrap()
            .status(),
        &AgentStatus::Stopped
    );
}

#[tokio::test]
async fn turn_finished_notifies_mailbox() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let mailbox = mailbox(&fx);
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    service
        .send_input(ProjectScope::Owner, agent.id(), "working".into())
        .await
        .unwrap();
    mailbox
        .send(
            ProjectScope::Owner,
            project.id(),
            Sender::User,
            Recipient::Agent { id: agent.id() },
            MessageKind::Note,
            "ping".into(),
            "please read after turn".into(),
            None,
        )
        .await
        .unwrap();
    assert_eq!(fx.deliverer.recorded().len(), 0);
    fx.connector
        .session(agent.id())
        .unwrap()
        .emit_turn_finished()
        .await;
    // Delivery runs detached from `emit`, so poll briefly instead of asserting immediately.
    let recorded = wait_for_delivery(&fx.deliverer, 1).await;
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].0, agent.id());
    assert!(recorded[0].1.contains("ping"));
}

/// Polls `deliverer` until it has at least `min_len` recorded deliveries or a short deadline
/// elapses (mailbox delivery after `TurnFinished` runs on a detached task).
async fn wait_for_delivery(
    deliverer: &RecordingDeliverer,
    min_len: usize,
) -> Vec<(AgentId, String)> {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        let recorded = deliverer.recorded();
        if recorded.len() >= min_len || tokio::time::Instant::now() >= deadline {
            return recorded;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

#[tokio::test]
async fn a_daemon_stop_puts_working_agents_to_sleep_and_a_message_wakes_them() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, working) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    let stopped = kas_app::testing::spawn_sample_worker(&service, project.id(), "stopped").await;
    service
        .stop(ProjectScope::Owner, stopped.id())
        .await
        .unwrap();
    service
        .send_input(ProjectScope::Owner, working.id(), "work".into())
        .await
        .unwrap();

    service.suspend_all().await;

    let slept = service
        .get(ProjectScope::Owner, working.id())
        .await
        .unwrap();
    assert_eq!(slept.status(), &AgentStatus::Asleep);
    assert!(slept.session_id().is_some());
    assert!(!service.has_live_session(working.id()));

    let restarted = agents(&fx);
    restarted.recover_after_crash().await.unwrap();
    assert_eq!(
        agent_row(&restarted, stopped.id()).await.status(),
        &AgentStatus::Stopped
    );
    restarted
        .send_input(ProjectScope::Owner, working.id(), "go on".into())
        .await
        .unwrap();
    assert_eq!(
        agent_row(&restarted, working.id()).await.status(),
        &AgentStatus::Running
    );
}

#[tokio::test]
async fn recover_after_a_crash_puts_a_working_agent_with_a_workspace_to_sleep() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, working) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    service
        .send_input(ProjectScope::Owner, working.id(), "work".into())
        .await
        .unwrap();

    let restarted = agents(&fx);
    let recovered = restarted.recover_after_crash().await.unwrap();

    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].status(), &AgentStatus::Asleep);
    assert_eq!(recovered[0].session_id(), working.session_id());
}

#[tokio::test]
async fn resume_starts_a_stopped_agent_again() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, worker) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    service
        .stop(ProjectScope::Owner, worker.id())
        .await
        .unwrap();

    let resumed = service
        .resume(ProjectScope::Owner, worker.id())
        .await
        .unwrap();

    assert_eq!(resumed.status(), &AgentStatus::Idle);
    assert!(service.has_live_session(worker.id()));
}

#[tokio::test]
async fn resume_starts_a_failed_agent_again_with_its_session() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, worker) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    let mut failed = agent_row(&service, worker.id()).await;
    failed
        .apply(kas_domain::AgentCommand::Fail {
            reason: "process exited".into(),
        })
        .unwrap();
    fx.deps.agents.save(&failed).await.unwrap();

    let restarted = agents(&fx);
    let resumed = restarted
        .resume(ProjectScope::Owner, worker.id())
        .await
        .unwrap();

    assert_eq!(resumed.status(), &AgentStatus::Idle);
    assert!(restarted.has_live_session(worker.id()));
}

#[tokio::test]
async fn a_session_that_does_not_close_keeps_no_other_agent_from_being_saved() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, first) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    let second = kas_app::testing::spawn_sample_worker(&service, project.id(), "second").await;
    for id in [first.id(), second.id()] {
        fx.connector.session(id).unwrap().hang_close();
    }

    let limit = std::time::Duration::from_millis(500);
    let stopped = tokio::time::timeout(limit, service.suspend_all()).await;

    assert!(stopped.is_err(), "the sessions hang");
    for id in [first.id(), second.id()] {
        assert_eq!(agent_row(&service, id).await.status(), &AgentStatus::Asleep);
        assert!(fx.connector.session(id).unwrap().record().closed);
    }
}

#[tokio::test]
async fn crash_recovery_leaves_removed_agents_alone() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    // Created with a workspace is what recovery would queue a start for.
    let mut agent = seed_agent(&fx, project.id(), "gone", AgentStatus::Created, None).await;
    agent.set_workspace(kas_domain::AgentWorkspace::InPlace {
        cwd: project.root().to_path_buf(),
    });
    agent.remove(fx.deps.clock.now()).unwrap();
    fx.deps.agents.save(&agent).await.unwrap();
    let service = agents(&fx);

    let recovered = service.recover_after_crash().await.unwrap();

    assert_eq!(recovered, []);
    assert_eq!(service.slots_snapshot().2.len(), 0);
}
