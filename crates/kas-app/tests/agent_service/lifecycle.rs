use super::*;
use kas_app::testing::sample_model;
use kas_domain::{AgentWorkspace, IsolationMode};

#[tokio::test]
async fn spawn_reaches_idle() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (_service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    assert_eq!(agent.status(), &AgentStatus::Idle);
    assert!(agent.session_id().is_some());
    assert!(agent.workspace().is_some());
    let path = agent.workspace().unwrap().cwd();
    assert_eq!(path, project.root());
    assert!(matches!(
        agent.workspace(),
        Some(AgentWorkspace::InPlace { .. })
    ));
    assert!(fx.connector.session(agent.id()).is_some());
}

#[tokio::test]
async fn spawn_in_place_zero_repos_skips_worktree() {
    let fx = fixture();
    let plain = tempfile::tempdir().unwrap();
    let project = ProjectService::new(fx.deps.clone())
        .create(NewProject {
            name: ProjectName::new("Docs").unwrap(),
            root: plain.path().to_path_buf(),
            description: None,
            icon: ProjectIcon::Monogram,
        })
        .await
        .unwrap();
    assert_eq!(project.repos().len(), 0);
    let (_service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    assert_eq!(agent.workspace().unwrap().cwd(), project.root());
    assert!(matches!(
        agent.workspace(),
        Some(AgentWorkspace::InPlace { .. })
    ));
    assert_eq!(fx.workspace.created().len(), 0);
}

#[tokio::test]
async fn spawn_worktrees_unborn_repo_validates() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let mut stored = project.clone();
    stored.set_isolation(IsolationMode::Worktrees);
    fx.deps.projects.save(&stored).await.unwrap();
    let err = agents(&fx)
        .spawn(
            project.id(),
            AgentName::new("solo").unwrap(),
            RoleName::new("qa").unwrap(),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Auto,
        )
        .await
        .unwrap_err();
    assert!(err.to_string().contains("repository has no commits yet"));
    assert_eq!(fx.workspace.created().len(), 0);
}

#[tokio::test]
async fn spawn_worktrees_uses_committed_repo() {
    let fx = fixture();
    let git = make_git_dir();
    kas_app::testing::mark_bare_git_committed(git.path(), "main");
    let projects = ProjectService::new(fx.deps.clone());
    let project = projects
        .create(NewProject {
            name: ProjectName::new("Born").unwrap(),
            root: git.path().to_path_buf(),
            description: None,
            icon: ProjectIcon::Monogram,
        })
        .await
        .unwrap();
    let project = projects
        .set_isolation(project.id(), IsolationMode::Worktrees)
        .await
        .unwrap();
    let (_service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    assert!(matches!(
        agent.workspace(),
        Some(AgentWorkspace::Worktree { .. })
    ));
    assert_eq!(fx.workspace.created().len(), 1);
    let expected = project
        .root()
        .join(".kas")
        .join("worktrees")
        .join("worker")
        .join(project.root().file_name().unwrap());
    assert_eq!(agent.workspace().unwrap().cwd(), expected);
}

#[tokio::test]
async fn send_input_runs_turn() {
    let fx = fixture();
    let (_git, service, agent) =
        spawn_worker_prompted(&fx, PermissionMode::Manual, "do the thing").await;
    let running = service
        .get(kas_app::ProjectScope::Owner, agent.id())
        .await
        .unwrap();
    assert_eq!(running.status(), &AgentStatus::Running);
    let fake = fx.connector.session(agent.id()).unwrap();
    assert_eq!(fake.record().prompts, vec!["do the thing".to_owned()]);
    fake.emit_turn_finished().await;
    let idle = service
        .get(kas_app::ProjectScope::Owner, agent.id())
        .await
        .unwrap();
    assert_eq!(idle.status(), &AgentStatus::Idle);
}

async fn spawn_busy_manual(
    fx: &Fixture,
) -> (tempfile::TempDir, kas_app::AgentService, kas_domain::Agent) {
    let (git, project) = create_project(fx).await.unwrap();
    let (service, agent) = spawn_worker(fx, project.id(), PermissionMode::Manual).await;
    service
        .send_input(kas_app::ProjectScope::Owner, agent.id(), "busy".into())
        .await
        .unwrap();
    (git, service, agent)
}

#[tokio::test]
async fn pause_and_resume() {
    let fx = fixture();
    let (_git, service, agent) = spawn_busy_manual(&fx).await;
    let paused = service
        .pause(kas_app::ProjectScope::Owner, agent.id())
        .await
        .unwrap();
    assert_eq!(paused.status(), &AgentStatus::Paused);
    assert_eq!(session_cancels(&fx, agent.id()), 1);
    let resumed = service
        .resume(kas_app::ProjectScope::Owner, agent.id())
        .await
        .unwrap();
    assert_eq!(resumed.status(), &AgentStatus::Running);
}

#[tokio::test]
async fn pause_from_waiting_limit() {
    let fx = fixture();
    let (_git, service, agent) = spawn_busy_manual(&fx).await;
    let mut limited = service
        .get(kas_app::ProjectScope::Owner, agent.id())
        .await
        .unwrap();
    limited
        .apply(AgentCommand::LimitHit {
            provider: limited.model().provider.clone(),
            resets_at: None,
        })
        .unwrap();
    fx.deps.agents.save(&limited).await.unwrap();
    assert!(matches!(
        service
            .get(kas_app::ProjectScope::Owner, agent.id())
            .await
            .unwrap()
            .status(),
        AgentStatus::WaitingLimit { .. }
    ));
    let paused = service
        .pause(kas_app::ProjectScope::Owner, agent.id())
        .await
        .unwrap();
    assert_eq!(paused.status(), &AgentStatus::Paused);
    assert_eq!(session_cancels(&fx, agent.id()), 1);
}

#[tokio::test]
async fn stop_keeps_session_id() {
    let fx = fixture();
    let (_git, service, agent) = spawn_manual_worker(&fx).await;
    let session_id = agent.session_id().cloned();
    assert!(session_id.is_some());
    let stopped = service
        .stop(kas_app::ProjectScope::Owner, agent.id())
        .await
        .unwrap();
    assert_eq!(stopped.status(), &AgentStatus::Stopped);
    assert_eq!(stopped.session_id(), session_id.as_ref());
    assert!(fx.connector.session(agent.id()).unwrap().record().closed);
    let err = service
        .send_input(kas_app::ProjectScope::Owner, agent.id(), "nope".into())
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
    let (_git, service, agent) = spawn_manual_worker(&fx).await;
    service
        .stop(kas_app::ProjectScope::Owner, agent.id())
        .await
        .unwrap();
    assert_eq!(fx.mcp.revoked(), vec![agent.id()]);
}

#[tokio::test]
async fn restart_resumes_stopped_agent_with_fresh_mcp_credentials() {
    let fx = fixture();
    let (_git, service, agent) = spawn_manual_worker(&fx).await;
    assert!(agent.session_id().is_some());
    service
        .stop(kas_app::ProjectScope::Owner, agent.id())
        .await
        .unwrap();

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
