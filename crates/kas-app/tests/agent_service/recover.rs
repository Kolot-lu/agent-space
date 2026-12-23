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
