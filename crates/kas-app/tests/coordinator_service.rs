//! Unit tests for [`CoordinatorService`] on in-memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

pub(crate) use kas_app::testing::{
    FakeConnector, FakeMcpAccess, FakeSettingsRepo, FakeWorkspace, RecordingEventBus,
    mark_bare_git_committed, memory_deps_with_mcp, write_bare_git_dir,
};
pub(crate) use kas_app::{
    AppError, AppEvent, CoordinatorService, Deps, MailboxService, ProjectService, SettingsService,
};
pub(crate) use kas_domain::{
    AgentKind, ModelChoice, ModelDefaults, ModelId, PermissionMode, Project, ProjectName,
    ProviderId,
};
pub(crate) use std::sync::Arc;

pub(crate) struct Fixture {
    pub(crate) deps: Deps,
    pub(crate) bus: Arc<RecordingEventBus>,
    pub(crate) connector: Arc<FakeConnector>,
    pub(crate) workspace: Arc<FakeWorkspace>,
    pub(crate) settings: Arc<SettingsService>,
    pub(crate) agents: Arc<kas_app::AgentService>,
    pub(crate) coordinator: Arc<CoordinatorService>,
    pub(crate) mailbox: Arc<MailboxService>,
}

pub(crate) fn provider(id: &str) -> ProviderId {
    ProviderId::new(id).expect("provider id")
}

pub(crate) fn model(provider_id: &str) -> ModelChoice {
    ModelChoice {
        provider: provider(provider_id),
        model: ModelId::new("default").expect("model id"),
        reasoning_effort: None,
    }
}

pub(crate) async fn fixture(global_provider: &str) -> Fixture {
    fixture_with(global_provider, |deps| deps).await
}

/// Like [`fixture`]; `wrap` may swap ports of the in-memory deps before services are built.
pub(crate) async fn fixture_with(
    global_provider: &str,
    wrap: impl FnOnce(Deps) -> Deps,
) -> Fixture {
    let bus = Arc::new(RecordingEventBus::new());
    let connector = Arc::new(FakeConnector::new());
    connector
        .allow_model(global_provider, "default", &[], true)
        .expect("global catalog");
    let mcp = Arc::new(FakeMcpAccess::new());
    let workspace_root = std::env::temp_dir().join("kas-app-coordinator-service-wt");
    let workspace = Arc::new(FakeWorkspace::new(workspace_root));
    let deps = wrap(memory_deps_with_mcp(
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        Arc::clone(&workspace) as Arc<dyn kas_app::Workspace>,
        mcp as Arc<dyn kas_app::McpAccess>,
    ));
    let (agents, mailbox) = kas_app::build_agent_graph(deps.clone());
    let settings = Arc::new(
        SettingsService::load(
            Arc::new(FakeSettingsRepo::new()),
            Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
            Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
            ModelDefaults {
                coordinator: model(global_provider),
                worker: model(global_provider),
            },
        )
        .await
        .expect("load settings"),
    );
    let coordinator = Arc::new(CoordinatorService::new(
        deps.clone(),
        Arc::clone(&agents),
        Arc::clone(&mailbox),
        Arc::clone(&settings),
    ));
    Fixture {
        deps,
        bus,
        connector,
        workspace,
        settings,
        agents,
        coordinator,
        mailbox,
    }
}

pub(crate) async fn coordinator_on(
    fx: &Fixture,
    project: kas_domain::ProjectId,
) -> kas_domain::Agent {
    fx.deps
        .agents
        .list_by_project(project)
        .await
        .expect("list")
        .into_iter()
        .find(|agent| agent.kind() == AgentKind::Coordinator)
        .expect("coordinator")
}

pub(crate) async fn make_project(fx: &Fixture, name: &str) -> (tempfile::TempDir, Project) {
    let git = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(git.path(), "main");
    let projects = ProjectService::new(fx.deps.clone());
    let project = projects
        .create(kas_app::NewProject {
            name: ProjectName::new(name).expect("project name"),
            root: git.path().to_path_buf(),
            description: None,
            icon: kas_domain::ProjectIcon::Monogram,
        })
        .await
        .expect("create project");
    (git, project)
}

#[path = "coordinator_service/ensure.rs"]
mod ensure;
#[path = "coordinator_service/first_turn.rs"]
mod first_turn;
#[path = "coordinator_service/remove.rs"]
mod remove;
#[path = "coordinator_service/send.rs"]
mod send;
#[path = "support/user_messages.rs"]
mod user_messages;
