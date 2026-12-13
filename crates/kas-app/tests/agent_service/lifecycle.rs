use super::*;

#[tokio::test]
async fn spawn_reaches_idle() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (_service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    assert_eq!(agent.status(), &AgentStatus::Idle);
    assert!(agent.session_id().is_some());
    assert!(agent.worktree_path().is_some());
    let path = agent.worktree_path().unwrap();
    assert!(path.starts_with(&fx.workspace_root));
    assert!(fx.connector.session(agent.id()).is_some());
}

#[tokio::test]
async fn send_input_runs_turn() {
    let fx = fixture();
    let (_git, service, agent) =
        spawn_worker_prompted(&fx, PermissionMode::Manual, "do the thing").await;
    let running = service.get(agent.id()).await.unwrap();
    assert_eq!(running.status(), &AgentStatus::Running);
    let fake = fx.connector.session(agent.id()).unwrap();
    assert_eq!(fake.record().prompts, vec!["do the thing".to_owned()]);
    fake.emit_turn_finished().await;
    let idle = service.get(agent.id()).await.unwrap();
    assert_eq!(idle.status(), &AgentStatus::Idle);
}

#[tokio::test]
async fn pause_and_resume() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    service.send_input(agent.id(), "busy".into()).await.unwrap();
    let paused = service.pause(agent.id()).await.unwrap();
    assert_eq!(paused.status(), &AgentStatus::Paused);
    assert_eq!(
        fx.connector.session(agent.id()).unwrap().record().cancels,
        1
    );
    let resumed = service.resume(agent.id()).await.unwrap();
    assert_eq!(resumed.status(), &AgentStatus::Running);
}

#[tokio::test]
async fn stop_keeps_session_id() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    let session_id = agent.session_id().cloned();
    assert!(session_id.is_some());
    let stopped = service.stop(agent.id()).await.unwrap();
    assert_eq!(stopped.status(), &AgentStatus::Stopped);
    assert_eq!(stopped.session_id(), session_id.as_ref());
    assert!(fx.connector.session(agent.id()).unwrap().record().closed);
    let err = service
        .send_input(agent.id(), "nope".into())
        .await
        .expect_err("live map empty");
    assert!(matches!(
        err,
        kas_app::AppError::NotFound {
            entity: "agent_session",
            ..
        }
    ));
}

#[tokio::test]
async fn spawn_issues_mcp_credentials_by_kind() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (_service, worker) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    let (_service, coordinator) = spawn_coordinator(&fx, project.id()).await;

    let issued = fx.mcp.issued();
    let worker_issue = issued
        .iter()
        .find(|c| c.agent == worker.id())
        .expect("worker credential issued");
    assert_eq!(worker_issue.toolset, McpToolset::Worker);
    assert_eq!(worker_issue.project, project.id());

    let coord_issue = issued
        .iter()
        .find(|c| c.agent == coordinator.id())
        .expect("coordinator credential issued");
    assert_eq!(coord_issue.toolset, McpToolset::Coordinator);
}

#[tokio::test]
async fn stop_revokes_mcp_credentials() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    service.stop(agent.id()).await.unwrap();
    assert_eq!(fx.mcp.revoked(), vec![agent.id()]);
}

#[tokio::test]
async fn restart_resumes_stopped_agent_with_fresh_mcp_credentials() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    assert!(agent.session_id().is_some());
    service.stop(agent.id()).await.unwrap();

    let restarted = service.restart(agent.id()).await.unwrap();
    assert_eq!(restarted.status(), &AgentStatus::Idle);
    assert!(restarted.session_id().is_some());

    let issued_for_agent = fx
        .mcp
        .issued()
        .into_iter()
        .filter(|c| c.agent == agent.id())
        .count();
    assert_eq!(
        issued_for_agent, 2,
        "spawn and restart should each issue credentials"
    );
}
