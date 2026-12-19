//! Harness helpers for attachment service tests.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

use kas_app::testing::{
    FakeConnector, FakeMcpAccess, FakeWorkspace, RecordingDeliverer, RecordingEventBus,
    memory_deps, memory_deps_with_mcp, sample_model, write_bare_git_dir,
};
use kas_app::{
    ATTACHMENT_MAX_BYTES, AgentService, AppError, AttachmentService, Deps, MailboxService,
    MessageDeliverer, NewProject, ProjectService,
};
use kas_domain::{AgentKind, AgentName, PermissionMode, ProjectIcon, ProjectName, RoleName};
use std::sync::Arc;

pub(crate) struct Harness {
    pub(crate) deps: Deps,
    pub(crate) connector: Arc<FakeConnector>,
    pub(crate) deliverer: Arc<RecordingDeliverer>,
}

pub(crate) fn harness() -> Harness {
    let bus = Arc::new(RecordingEventBus::new());
    let connector = Arc::new(FakeConnector::new());
    let mcp = Arc::new(FakeMcpAccess::new());
    let workspace = Arc::new(FakeWorkspace::new(
        std::env::temp_dir().join("kas-app-attachments-wt"),
    ));
    let deps = memory_deps_with_mcp(
        bus as Arc<dyn kas_app::EventBus>,
        Arc::clone(&connector) as Arc<dyn kas_app::AgentConnector>,
        workspace as Arc<dyn kas_app::Workspace>,
        mcp as Arc<dyn kas_app::McpAccess>,
    );
    Harness {
        deps,
        connector,
        deliverer: Arc::new(RecordingDeliverer::new()),
    }
}

pub(crate) async fn ready_files() -> (
    Harness,
    tempfile::TempDir,
    kas_domain::Project,
    AttachmentService,
) {
    let hx = harness();
    let git = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(git.path(), "main");
    let project = ProjectService::new(hx.deps.clone())
        .create(NewProject {
            name: ProjectName::new("Demo").unwrap(),
            root: git.path().to_path_buf(),
            description: None,
            icon: ProjectIcon::Monogram,
        })
        .await
        .unwrap();
    let service = AttachmentService::new(hx.deps.clone());
    (hx, git, project, service)
}

pub(crate) fn too_large_bytes() -> Vec<u8> {
    vec![1_u8; usize::try_from(ATTACHMENT_MAX_BYTES).unwrap() + 1]
}

pub(crate) fn is_validation(err: &AppError) -> bool {
    matches!(err, AppError::Validation(_))
}

pub(crate) async fn spawn_idle(
    hx: &Harness,
    project: kas_domain::ProjectId,
) -> (AgentService, kas_domain::Agent) {
    let mailbox = Arc::new(MailboxService::new(
        hx.deps.clone(),
        Arc::clone(&hx.deliverer) as Arc<dyn MessageDeliverer>,
    ));
    let agents = AgentService::new(hx.deps.clone(), mailbox);
    let agent = agents
        .spawn(
            project,
            worker_name(),
            worker_role(),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .unwrap();
    (agents, agent)
}

fn worker_name() -> AgentName {
    AgentName::new("worker").unwrap()
}

fn worker_role() -> RoleName {
    RoleName::new("core").unwrap()
}

pub(crate) fn mailbox_deps() -> (Deps, Arc<RecordingDeliverer>) {
    let bus = Arc::new(RecordingEventBus::new());
    let deps = memory_deps(
        bus as Arc<dyn kas_app::EventBus>,
        Arc::new(kas_app::testing::RejectingConnector),
        Arc::new(kas_app::testing::RejectingWorkspace),
    );
    (deps, Arc::new(RecordingDeliverer::new()))
}

pub(crate) async fn save_idle_worker(
    deps: &Deps,
    agent_id: kas_domain::AgentId,
    project: kas_domain::ProjectId,
) {
    let mut agent = kas_domain::Agent::new(
        agent_id,
        project,
        worker_name(),
        worker_role(),
        AgentKind::Worker,
        sample_model(),
        PermissionMode::Manual,
    );
    agent.apply(kas_domain::AgentCommand::Start).unwrap();
    agent.apply(kas_domain::AgentCommand::SessionReady).unwrap();
    deps.agents.save(&agent).await.unwrap();
}
