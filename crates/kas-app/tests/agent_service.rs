//! Unit tests for [`AgentService`] on in-memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::{McpToolset, PermissionPrompt};
use kas_app::testing::{
    FakeConnector, FakeMcpAccess, FakeWorkspace, RecordingDeliverer, RecordingEventBus,
    memory_deps_with_mcp, sample_model, write_bare_git_dir,
};
use kas_app::{
    AgentService, AppEvent, AppResult, Deps, MailboxService, MessageDeliverer, ProjectService,
};
use kas_domain::{
    Agent, AgentCommand, AgentId, AgentKind, AgentName, AgentStatus, Answerer, MessageKind,
    PermissionMode, PermissionOption, PermissionOptionKind, PermissionRequest, PermissionRequestId,
    PermissionStatus, ProjectName, Recipient, RoleName, Sender, SessionId,
};
use std::path::PathBuf;
use std::sync::Arc;

struct Fixture {
    deps: Deps,
    bus: Arc<RecordingEventBus>,
    connector: Arc<FakeConnector>,
    mcp: Arc<FakeMcpAccess>,
    deliverer: Arc<RecordingDeliverer>,
    workspace_root: PathBuf,
}

fn make_git_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(dir.path(), "main");
    dir
}

fn fixture() -> Fixture {
    let bus = Arc::new(RecordingEventBus::new());
    let connector = Arc::new(FakeConnector::new());
    let mcp = Arc::new(FakeMcpAccess::new());
    let workspace_root = std::env::temp_dir().join("kas-app-agent-service-wt");
    let workspace = Arc::new(FakeWorkspace::new(workspace_root.clone()));
    let deps = memory_deps_with_mcp(
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        workspace as Arc<dyn kas_app::Workspace>,
        Arc::clone(&mcp) as Arc<dyn kas_app::McpAccess>,
    );
    let deliverer = Arc::new(RecordingDeliverer::new());
    Fixture {
        deps,
        bus,
        connector,
        mcp,
        deliverer,
        workspace_root,
    }
}

fn mailbox(fx: &Fixture) -> Arc<MailboxService> {
    Arc::new(MailboxService::new(
        fx.deps.clone(),
        Arc::clone(&fx.deliverer) as Arc<dyn MessageDeliverer>,
    ))
}

fn agents(fx: &Fixture) -> AgentService {
    AgentService::new(fx.deps.clone(), mailbox(fx))
}

async fn create_project(fx: &Fixture) -> AppResult<(tempfile::TempDir, kas_domain::Project)> {
    let git = make_git_dir();
    let projects = ProjectService::new(fx.deps.clone());
    let project = projects
        .create(ProjectName::new("Demo").unwrap(), git.path().to_path_buf())
        .await?;
    Ok((git, project))
}

fn allow_options() -> Vec<PermissionOption> {
    // Keep labels short so this fixture does not mirror domain unit-test options verbatim.
    vec![
        PermissionOption {
            id: "allow".into(),
            label: "ok".into(),
            kind: PermissionOptionKind::AllowOnce,
        },
        PermissionOption {
            id: "reject".into(),
            label: "no".into(),
            kind: PermissionOptionKind::RejectOnce,
        },
    ]
}

async fn spawn_worker(
    fx: &Fixture,
    project: kas_domain::ProjectId,
    mode: PermissionMode,
) -> (AgentService, Agent) {
    let service = agents(fx);
    let agent = service
        .spawn(
            project,
            AgentName::new("worker").unwrap(),
            RoleName::new("core").unwrap(),
            AgentKind::Worker,
            sample_model(),
            mode,
        )
        .await
        .unwrap();
    (service, agent)
}

async fn spawn_coordinator(fx: &Fixture, project: kas_domain::ProjectId) -> (AgentService, Agent) {
    let service = agents(fx);
    let agent = service
        .spawn(
            project,
            AgentName::new("coordinator").unwrap(),
            RoleName::new("coordinator").unwrap(),
            AgentKind::Coordinator,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .unwrap();
    (service, agent)
}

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
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    service
        .send_input(agent.id(), "do the thing".into())
        .await
        .unwrap();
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

async fn prompt_bash(fx: &Fixture, agent_id: AgentId) -> kas_domain::PermissionRequestId {
    fx.connector
        .session(agent_id)
        .unwrap()
        .request_permission(PermissionPrompt {
            tool_title: "Bash".into(),
            description: "run ls".into(),
            options: allow_options(),
        })
        .await
}

#[tokio::test]
async fn permission_manual_stays_pending() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    service
        .send_input(agent.id(), "need tool".into())
        .await
        .unwrap();
    let request_id = prompt_bash(&fx, agent.id()).await;
    let request = fx.deps.permissions.get(request_id).await.unwrap().unwrap();
    assert!(matches!(request.status(), PermissionStatus::Pending));
    assert_eq!(
        service.get(agent.id()).await.unwrap().status(),
        &AgentStatus::WaitingPermission
    );
    assert_eq!(
        fx.connector
            .session(agent.id())
            .unwrap()
            .record()
            .answers
            .len(),
        0
    );
}

#[tokio::test]
async fn permission_auto_allows() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Auto).await;
    service
        .send_input(agent.id(), "need tool".into())
        .await
        .unwrap();
    let request_id = prompt_bash(&fx, agent.id()).await;
    let request = fx.deps.permissions.get(request_id).await.unwrap().unwrap();
    assert!(matches!(
        request.status(),
        PermissionStatus::Answered {
            option_id,
            by: Answerer::Policy,
        } if option_id == "allow"
    ));
    assert_eq!(
        service.get(agent.id()).await.unwrap().status(),
        &AgentStatus::Running
    );
    let answers = fx.connector.session(agent.id()).unwrap().record().answers;
    assert_eq!(answers, vec![(request_id, "allow".into())]);
}

async fn seed_agent(
    fx: &Fixture,
    project: kas_domain::ProjectId,
    name: &str,
    status: AgentStatus,
    session: Option<&str>,
) -> Agent {
    let id = AgentId::from_uuid(fx.deps.ids.next_uuid());
    let mut agent = Agent::new(
        id,
        project,
        AgentName::new(name).unwrap(),
        RoleName::new("core").unwrap(),
        AgentKind::Worker,
        sample_model(),
        PermissionMode::Manual,
    );
    match status {
        AgentStatus::Created => {}
        AgentStatus::Starting => {
            agent.apply(AgentCommand::Start).unwrap();
        }
        AgentStatus::Idle => {
            agent.apply(AgentCommand::Start).unwrap();
            agent.apply(AgentCommand::SessionReady).unwrap();
        }
        AgentStatus::Running => {
            agent.apply(AgentCommand::Start).unwrap();
            agent.apply(AgentCommand::TurnStarted).unwrap();
        }
        AgentStatus::WaitingPermission => {
            agent.apply(AgentCommand::Start).unwrap();
            agent.apply(AgentCommand::TurnStarted).unwrap();
            agent.apply(AgentCommand::PermissionRequested).unwrap();
        }
        AgentStatus::WaitingLimit {
            provider,
            resets_at,
        } => {
            agent.apply(AgentCommand::Start).unwrap();
            agent.apply(AgentCommand::TurnStarted).unwrap();
            agent
                .apply(AgentCommand::LimitHit {
                    provider,
                    resets_at,
                })
                .unwrap();
        }
        AgentStatus::Pausing => {
            agent.apply(AgentCommand::Start).unwrap();
            agent.apply(AgentCommand::TurnStarted).unwrap();
            agent.apply(AgentCommand::Pause).unwrap();
        }
        AgentStatus::Paused => {
            agent.apply(AgentCommand::Start).unwrap();
            agent.apply(AgentCommand::TurnStarted).unwrap();
            agent.apply(AgentCommand::Pause).unwrap();
            agent.apply(AgentCommand::PauseCompleted).unwrap();
        }
        AgentStatus::Stopped => {
            agent.apply(AgentCommand::Start).unwrap();
            agent.apply(AgentCommand::SessionReady).unwrap();
            agent.apply(AgentCommand::Stop).unwrap();
        }
        AgentStatus::Failed { reason } => {
            agent.apply(AgentCommand::Fail { reason }).unwrap();
        }
    }
    if let Some(session_id) = session {
        agent.set_session(SessionId::new(session_id).unwrap());
    }
    fx.deps.agents.save(&agent).await.unwrap();
    agent
}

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
    let loaded = service.get(seeded.id()).await.unwrap();
    assert_eq!(loaded.status(), &AgentStatus::Stopped);
    assert_eq!(loaded.session_id(), session_before.as_ref());
}

#[tokio::test]
async fn recover_after_crash_leaves_idle_and_stopped() {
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
    assert_eq!(recovered.as_slice(), &[]);
    assert_eq!(
        service.get(idle.id()).await.unwrap().status(),
        &AgentStatus::Idle
    );
    assert_eq!(
        service.get(stopped.id()).await.unwrap().status(),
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
        service.get(seeded.id()).await.unwrap().status(),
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
        .send_input(agent.id(), "working".into())
        .await
        .unwrap();
    mailbox
        .send(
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

fn agent_saved_modes(bus: &RecordingEventBus) -> Vec<PermissionMode> {
    bus.published()
        .into_iter()
        .filter_map(|event| match event {
            AppEvent::AgentSaved { agent } => Some(agent.permission_mode()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn set_permission_mode_live_updates_session_and_publishes() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    let before = agent_saved_modes(&fx.bus).len();
    let updated = service
        .set_permission_mode(agent.id(), PermissionMode::Auto)
        .await
        .unwrap();
    assert_eq!(updated.permission_mode(), PermissionMode::Auto);
    assert_eq!(
        fx.connector
            .session(agent.id())
            .unwrap()
            .record()
            .permission_modes,
        vec![PermissionMode::Auto]
    );
    let modes = agent_saved_modes(&fx.bus);
    assert!(modes.len() > before);
    assert_eq!(modes.last().copied(), Some(PermissionMode::Auto));
}

#[tokio::test]
async fn set_permission_mode_non_live_stores_without_session_call() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let seeded = seed_agent(
        &fx,
        project.id(),
        "offline",
        AgentStatus::Stopped,
        Some("sess-offline"),
    )
    .await;
    let service = agents(&fx);
    let updated = service
        .set_permission_mode(seeded.id(), PermissionMode::AcceptEdits)
        .await
        .unwrap();
    assert_eq!(updated.permission_mode(), PermissionMode::AcceptEdits);
    assert!(fx.connector.session(seeded.id()).is_none());
}

#[tokio::test]
async fn set_permission_mode_session_error_leaves_stored_mode() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    fx.connector
        .session(agent.id())
        .unwrap()
        .fail_next_set_permission_mode();
    let err = service
        .set_permission_mode(agent.id(), PermissionMode::Auto)
        .await
        .expect_err("session failure");
    assert!(matches!(err, kas_app::AppError::Provider(_)));
    assert_eq!(
        service.get(agent.id()).await.unwrap().permission_mode(),
        PermissionMode::Manual
    );
}

async fn seed_pending(fx: &Fixture, agent_id: AgentId, title: &str) -> PermissionRequestId {
    let id = PermissionRequestId::from_uuid(fx.deps.ids.next_uuid());
    let request = PermissionRequest::new(
        id,
        agent_id,
        title.into(),
        "run ls".into(),
        allow_options(),
        fx.deps.clock.now(),
    )
    .unwrap();
    fx.deps.permissions.save(&request).await.unwrap();
    id
}

#[tokio::test]
async fn set_permission_mode_auto_answers_pending_by_policy() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, agent) = spawn_worker(&fx, project.id(), PermissionMode::Manual).await;
    let first = seed_pending(&fx, agent.id(), "Bash").await;
    let second = seed_pending(&fx, agent.id(), "Bash").await;
    service
        .set_permission_mode(agent.id(), PermissionMode::Auto)
        .await
        .unwrap();
    for request_id in [first, second] {
        let request = fx.deps.permissions.get(request_id).await.unwrap().unwrap();
        assert!(matches!(
            request.status(),
            PermissionStatus::Answered {
                option_id,
                by: Answerer::Policy,
            } if option_id == "allow"
        ));
    }
    let answers = fx.connector.session(agent.id()).unwrap().record().answers;
    assert_eq!(
        answers,
        vec![(first, "allow".into()), (second, "allow".into())]
    );
}

#[tokio::test]
async fn set_permission_mode_unknown_id_is_not_found() {
    let fx = fixture();
    let service = agents(&fx);
    let missing = AgentId::from_uuid(fx.deps.ids.next_uuid());
    let err = service
        .set_permission_mode(missing, PermissionMode::Auto)
        .await
        .expect_err("missing agent");
    assert!(matches!(
        err,
        kas_app::AppError::NotFound {
            entity: "agent",
            ..
        }
    ));
}
