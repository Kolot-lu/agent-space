//! Unit tests for [`AgentService`] on in-memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

pub(crate) use kas_app::ports::{McpToolset, PermissionPrompt};
pub(crate) use kas_app::testing::{
    FakeConnector, FakeMcpAccess, FakeWorkspace, RecordingDeliverer, RecordingEventBus,
    memory_deps_with_mcp, monogram_new_project, sample_model, write_bare_git_dir,
};
pub(crate) use kas_app::{
    AgentService, AppEvent, AppResult, Deps, MailboxService, MessageDeliverer, NewProject,
    ProjectScope, ProjectService,
};
pub(crate) use kas_domain::{
    Agent, AgentCommand, AgentId, AgentKind, AgentName, AgentStatus, Answerer, MessageKind,
    PermissionMode, PermissionOption, PermissionOptionKind, PermissionRequest, PermissionRequestId,
    PermissionStatus, ProjectIcon, ProjectName, Recipient, RoleName, Sender, SessionId,
};
pub(crate) use std::sync::Arc;

pub(crate) struct Fixture {
    pub(crate) deps: Deps,
    pub(crate) bus: Arc<RecordingEventBus>,
    pub(crate) connector: Arc<FakeConnector>,
    pub(crate) mcp: Arc<FakeMcpAccess>,
    pub(crate) deliverer: Arc<RecordingDeliverer>,
    pub(crate) workspace: Arc<FakeWorkspace>,
}

pub(crate) fn make_git_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(dir.path(), "main");
    dir
}

pub(crate) fn fixture() -> Fixture {
    let bus = Arc::new(RecordingEventBus::new());
    let connector = Arc::new(FakeConnector::new());
    let mcp = Arc::new(FakeMcpAccess::new());
    let workspace = Arc::new(FakeWorkspace::new(
        std::env::temp_dir().join("kas-app-agent-service-wt"),
    ));
    let deps = memory_deps_with_mcp(
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::clone(&workspace) as Arc<dyn kas_app::Workspace>,
        Arc::clone(&mcp) as Arc<dyn kas_app::McpAccess>,
    );
    let deliverer = Arc::new(RecordingDeliverer::new());
    Fixture {
        deps,
        bus,
        connector,
        mcp,
        deliverer,
        workspace,
    }
}

pub(crate) fn mailbox(fx: &Fixture) -> Arc<MailboxService> {
    Arc::new(MailboxService::new(
        fx.deps.clone(),
        Arc::clone(&fx.deliverer) as Arc<dyn MessageDeliverer>,
    ))
}

pub(crate) fn agents(fx: &Fixture) -> AgentService {
    AgentService::new(fx.deps.clone(), mailbox(fx))
}

pub(crate) async fn create_project(
    fx: &Fixture,
) -> AppResult<(tempfile::TempDir, kas_domain::Project)> {
    let git = make_git_dir();
    let projects = ProjectService::new(fx.deps.clone());
    let project = projects
        .create(monogram_new_project("Demo", git.path().to_path_buf()))
        .await?;
    Ok((git, project))
}

pub(crate) fn allow_options() -> Vec<PermissionOption> {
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

pub(crate) async fn spawn_worker_prompted(
    fx: &Fixture,
    mode: PermissionMode,
    prompt: &str,
) -> (tempfile::TempDir, AgentService, Agent) {
    let (git, project) = create_project(fx).await.unwrap();
    let (service, agent) = spawn_worker(fx, project.id(), mode).await;
    service
        .send_input(ProjectScope::Owner, agent.id(), prompt.into())
        .await
        .unwrap();
    (git, service, agent)
}

pub(crate) async fn spawn_manual_worker(
    fx: &Fixture,
) -> (tempfile::TempDir, kas_app::AgentService, kas_domain::Agent) {
    let (git, project) = create_project(fx).await.unwrap();
    let (service, agent) = spawn_worker(fx, project.id(), PermissionMode::Manual).await;
    (git, service, agent)
}

pub(crate) async fn assert_policy_allow(fx: &Fixture, request_id: PermissionRequestId) {
    let request = fx.deps.permissions.get(request_id).await.unwrap().unwrap();
    assert!(matches!(
        request.status(),
        PermissionStatus::Answered {
            option_id,
            by: Answerer::Policy,
        } if option_id == "allow"
    ));
}

pub(crate) fn session_cancels(fx: &Fixture, agent_id: AgentId) -> u32 {
    fx.connector.session(agent_id).unwrap().record().cancels
}

pub(crate) async fn spawn_worker(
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

pub(crate) async fn spawn_coordinator(
    fx: &Fixture,
    project: kas_domain::ProjectId,
) -> (AgentService, Agent) {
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

/// Fixture whose clock tests can move.
pub(crate) fn clocked_fixture() -> (Fixture, Arc<kas_app::testing::FixedClock>) {
    let mut fx = fixture();
    let clock = Arc::new(kas_app::testing::FixedClock::new(
        time::OffsetDateTime::UNIX_EPOCH,
    ));
    fx.deps.clock = Arc::clone(&clock) as Arc<dyn kas_app::Clock>;
    (fx, clock)
}

pub(crate) async fn spawn_kind(
    service: &AgentService,
    project: kas_domain::ProjectId,
    name: &str,
    kind: AgentKind,
) -> Agent {
    let (role, model) = (RoleName::new("core").unwrap(), sample_model());
    let name = AgentName::new(name).unwrap();
    service
        .spawn(project, name, role, kind, model, PermissionMode::Manual)
        .await
        .unwrap()
}

pub(crate) async fn agent_row(service: &AgentService, id: AgentId) -> Agent {
    service.get(ProjectScope::Owner, id).await.unwrap()
}

pub(crate) async fn seed_agent(
    fx: &Fixture,
    project: kas_domain::ProjectId,
    name: &str,
    status: AgentStatus,
    session: Option<&str>,
) -> Agent {
    let id = AgentId::from_uuid(fx.deps.ids.next_uuid());
    let mut agent = kas_app::testing::sample_worker(id, project, name);
    match status {
        AgentStatus::Created => {}
        AgentStatus::Starting => {
            agent.apply(AgentCommand::Start).unwrap();
        }
        AgentStatus::Idle => {
            agent.apply(AgentCommand::Start).unwrap();
            agent.apply(AgentCommand::SessionReady).unwrap();
        }
        AgentStatus::Asleep => {
            agent.apply(AgentCommand::Start).unwrap();
            agent.apply(AgentCommand::SessionReady).unwrap();
            agent.apply(AgentCommand::Sleep).unwrap();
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

#[path = "agent_service/checkouts.rs"]
mod checkouts;
#[path = "agent_service/checkouts_ops.rs"]
mod checkouts_ops;
#[path = "agent_service/chunk_burst.rs"]
mod chunk_burst;
#[path = "agent_service/delivery_limits.rs"]
mod delivery_limits;
#[path = "agent_service/drain.rs"]
mod drain;
#[path = "agent_service/exec_env.rs"]
mod exec_env;
#[path = "agent_service/lifecycle.rs"]
mod lifecycle;
#[path = "agent_service/lost_update.rs"]
mod lost_update;
#[path = "agent_service/model_switch.rs"]
mod model_switch;
#[path = "agent_service/paused.rs"]
mod paused;
#[path = "agent_service/permission_mode.rs"]
mod permission_mode;
#[path = "agent_service/permissions.rs"]
mod permissions;
#[path = "agent_service/permissions_closed.rs"]
mod permissions_closed;
#[path = "agent_service/read_only.rs"]
mod read_only;
#[path = "agent_service/recover.rs"]
mod recover;
#[path = "agent_service/remove.rs"]
mod remove;
#[path = "support/same_missing.rs"]
mod same_missing;
#[path = "agent_service/scope.rs"]
mod scope;
#[path = "agent_service/sessions.rs"]
mod sessions;
#[path = "agent_service/sleep.rs"]
mod sleep;
#[path = "agent_service/slots.rs"]
mod slots;
#[path = "agent_service/state_note.rs"]
mod state_note;
#[path = "agent_service/task_start.rs"]
mod task_start;
#[path = "agent_service/usage.rs"]
mod usage;
#[path = "agent_service/workspace.rs"]
mod workspace;
