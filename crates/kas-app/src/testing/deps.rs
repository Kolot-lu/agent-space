//! Shared in-memory [`Deps`] builders for service and adapter tests.

#![allow(clippy::expect_used, clippy::missing_panics_doc)]

use super::stubs::{RejectingConnector, RejectingWorkspace};
use crate::ports::{AgentConnector, McpAccess, NoopLaunchPrep, Workspace};
use crate::testing::{
    FakeAttachmentFiles, FakeEnvGuardFiles, FakeFolderScanner, FakeMcpAccess, FakeProjectAssets,
    FixedClock, InMemoryAccountUsageRepo, InMemoryAgentRepo, InMemoryAttachmentRepo,
    InMemoryEventLog, InMemoryIdentityUndoRepo, InMemoryLimitTimerRepo, InMemoryMessageRepo,
    InMemoryPermissionRepo, InMemoryProjectRepo, InMemoryTaskRepo, SequentialIdGen,
};
use crate::{Deps, EventBus, NewProject};
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, ModelChoice, ModelId, PermissionMode, ProjectIcon,
    ProjectId, ProjectName, ProviderId, RoleName,
};
use std::path::PathBuf;
use std::sync::Arc;
use time::OffsetDateTime;

/// Builds a fully in-memory [`Deps`] with the given bus, connector and workspace, and a fresh
/// [`FakeMcpAccess`] that tests have no handle on; use [`memory_deps_with_mcp`] to share one.
#[must_use]
pub fn memory_deps(
    bus: Arc<dyn EventBus>,
    connector: Arc<dyn AgentConnector>,
    workspace: Arc<dyn Workspace>,
) -> Deps {
    memory_deps_with_mcp(bus, connector, workspace, Arc::new(FakeMcpAccess::new()))
}

/// In-memory [`Deps`] with rejecting connector/workspace (no real agent spawn).
#[must_use]
pub fn rejecting_memory_deps(bus: Arc<dyn EventBus>) -> Deps {
    memory_deps(
        bus,
        Arc::new(RejectingConnector),
        Arc::new(RejectingWorkspace),
    )
}

/// Minimal [`NewProject`] with a monogram icon and no description.
#[must_use]
pub fn monogram_new_project(name: &str, root: PathBuf) -> NewProject {
    NewProject {
        name: ProjectName::new(name).expect("valid project name"),
        root,
        description: None,
        icon: ProjectIcon::Monogram,
    }
}

/// Builds a fully in-memory [`Deps`] with an explicit `mcp` double, for tests that need to
/// inspect recorded issue/revoke calls afterward.
#[must_use]
pub fn memory_deps_with_mcp(
    bus: Arc<dyn EventBus>,
    connector: Arc<dyn AgentConnector>,
    workspace: Arc<dyn Workspace>,
    mcp: Arc<dyn McpAccess>,
) -> Deps {
    let projects = Arc::new(InMemoryProjectRepo::new());
    let agents = Arc::new(InMemoryAgentRepo::new());
    let tasks = Arc::new(InMemoryTaskRepo::new());
    let messages = Arc::new(InMemoryMessageRepo::new());
    let permissions = Arc::new(InMemoryPermissionRepo::new());
    let event_log = Arc::new(InMemoryEventLog::new());
    projects.attach_data(crate::testing::InMemoryProjectDataLinks {
        agents: Arc::clone(&agents),
        tasks: Arc::clone(&tasks),
        messages: Arc::clone(&messages),
        permissions: Arc::clone(&permissions),
        event_log: Arc::clone(&event_log),
        onboarding: Arc::new(crate::testing::FakeOnboardingRepo::new()),
        tooling: Arc::new(crate::testing::FakeToolingRepo::new()),
        usage: None,
        reviews: None,
    });
    Deps {
        projects,
        agents,
        tasks,
        messages,
        permissions,
        identity_undo: Arc::new(InMemoryIdentityUndoRepo::new()),
        limit_timers: Arc::new(InMemoryLimitTimerRepo::new()),
        prompt_queue: Arc::new(crate::testing::InMemoryPromptQueueRepo::new()),
        account_usage: Arc::new(InMemoryAccountUsageRepo::new()),
        project_assets: Arc::new(FakeProjectAssets::new()),
        attachments: Arc::new(InMemoryAttachmentRepo::new()),
        attachment_files: Arc::new(FakeAttachmentFiles::new()),
        event_log,
        connector,
        mcp,
        workspace,
        folder_scanner: Arc::new(FakeFolderScanner::new()),
        bus,
        clock: Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH)),
        ids: Arc::new(SequentialIdGen::new()),
        launch: Arc::new(NoopLaunchPrep),
        env_guard: Arc::new(FakeEnvGuardFiles::new()),
        kas_bin: None,
        redaction: Arc::new(std::sync::OnceLock::new()),
        account_usage_refresh: Arc::new(std::sync::OnceLock::new()),
    }
}

/// The single `main` repo of a project, tracking branch `main`.
#[must_use]
pub fn main_repo(
    repo: kas_domain::RepoId,
    project: kas_domain::ProjectId,
    root: PathBuf,
) -> kas_domain::Repo {
    kas_domain::Repo::new(
        repo,
        project,
        kas_domain::RepoName::new("main").expect("repo name"),
        root,
        "main".into(),
        None,
        Vec::new(),
    )
    .expect("repo")
}

/// Writes a minimal `.git/HEAD` under `path` so project-create checks pass.
pub fn write_bare_git_dir(path: &std::path::Path, head_ref: &str) {
    std::fs::create_dir(path.join(".git")).expect("create .git");
    std::fs::write(
        path.join(".git").join("HEAD"),
        format!("ref: refs/heads/{head_ref}\n"),
    )
    .expect("write HEAD");
}

/// Plants a refs/heads tip so [`FakeFolderScanner`] treats the bare dir as having commits.
pub fn mark_bare_git_committed(path: &std::path::Path, head_ref: &str) {
    let heads = path.join(".git").join("refs").join("heads");
    std::fs::create_dir_all(&heads).expect("refs/heads");
    std::fs::write(
        heads.join(head_ref),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
    )
    .expect("write tip");
}

/// Sample Claude/opus model choice used by service unit tests.
#[must_use]
pub fn sample_model() -> ModelChoice {
    ModelChoice {
        provider: ProviderId::new("claude").expect("provider"),
        model: ModelId::new("opus").expect("model"),
        reasoning_effort: None,
    }
}

/// Worker used by context-delivery tests: `core` / Claude opus / manual permissions.
#[must_use]
pub fn sample_worker(id: AgentId, project: ProjectId, name: &str) -> Agent {
    let agent_name = AgentName::new(name).expect("name");
    let role = RoleName::new("core").expect("role");
    Agent::new(
        id,
        project,
        agent_name,
        role,
        AgentKind::Worker,
        sample_model(),
        PermissionMode::Manual,
    )
}

/// Spawns a [`sample_worker`]-style agent through `service`.
///
/// # Panics
/// When the spawn fails (test helper).
pub async fn spawn_sample_worker(
    service: &crate::AgentService,
    project: ProjectId,
    name: &str,
) -> Agent {
    let template = sample_worker(AgentId::from_uuid(uuid::Uuid::nil()), project, name);
    service
        .spawn(
            project,
            template.name().clone(),
            template.role().clone(),
            template.kind(),
            template.model().clone(),
            template.permission_mode(),
        )
        .await
        .expect("spawn sample worker")
}
