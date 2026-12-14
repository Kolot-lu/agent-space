//! Shared in-memory [`Deps`] builders for service and adapter tests.

#![allow(clippy::expect_used, clippy::missing_panics_doc)]

use crate::ports::{AgentConnector, McpAccess, NoopLaunchPrep, Workspace};
use crate::testing::{
    FakeFolderScanner, FakeMcpAccess, FixedClock, InMemoryAgentRepo, InMemoryEventLog,
    InMemoryMessageRepo, InMemoryPermissionRepo, InMemoryProjectRepo, InMemoryTaskRepo,
    SequentialIdGen,
};
use crate::{Deps, EventBus};
use kas_domain::{ModelChoice, ModelId, ProviderId};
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

/// Builds a fully in-memory [`Deps`] with an explicit `mcp` double, for tests that need to
/// inspect recorded issue/revoke calls afterward.
#[must_use]
pub fn memory_deps_with_mcp(
    bus: Arc<dyn EventBus>,
    connector: Arc<dyn AgentConnector>,
    workspace: Arc<dyn Workspace>,
    mcp: Arc<dyn McpAccess>,
) -> Deps {
    Deps {
        projects: Arc::new(InMemoryProjectRepo::new()),
        agents: Arc::new(InMemoryAgentRepo::new()),
        tasks: Arc::new(InMemoryTaskRepo::new()),
        messages: Arc::new(InMemoryMessageRepo::new()),
        permissions: Arc::new(InMemoryPermissionRepo::new()),
        event_log: Arc::new(InMemoryEventLog::new()),
        connector,
        mcp,
        workspace,
        folder_scanner: Arc::new(FakeFolderScanner::new()),
        bus,
        clock: Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH)),
        ids: Arc::new(SequentialIdGen::new()),
        launch: Arc::new(NoopLaunchPrep),
    }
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
