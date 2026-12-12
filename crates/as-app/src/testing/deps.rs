//! Shared in-memory [`Deps`] builders for service and adapter tests.

#![allow(clippy::expect_used, clippy::missing_panics_doc)]

use crate::ports::{AgentConnector, Workspace};
use crate::testing::{
    FixedClock, InMemoryAgentRepo, InMemoryEventLog, InMemoryMessageRepo, InMemoryPermissionRepo,
    InMemoryProjectRepo, InMemoryTaskRepo, SequentialIdGen,
};
use crate::{Deps, EventBus};
use as_domain::{ModelChoice, ModelId, ProviderId};
use std::sync::Arc;
use time::OffsetDateTime;

/// Builds a fully in-memory [`Deps`] with the given bus, connector and workspace.
#[must_use]
pub fn memory_deps(
    bus: Arc<dyn EventBus>,
    connector: Arc<dyn AgentConnector>,
    workspace: Arc<dyn Workspace>,
) -> Deps {
    Deps {
        projects: Arc::new(InMemoryProjectRepo::new()),
        agents: Arc::new(InMemoryAgentRepo::new()),
        tasks: Arc::new(InMemoryTaskRepo::new()),
        messages: Arc::new(InMemoryMessageRepo::new()),
        permissions: Arc::new(InMemoryPermissionRepo::new()),
        event_log: Arc::new(InMemoryEventLog::new()),
        connector,
        workspace,
        bus,
        clock: Arc::new(FixedClock::new(OffsetDateTime::UNIX_EPOCH)),
        ids: Arc::new(SequentialIdGen::new()),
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

/// Sample Claude/opus model choice used by service unit tests.
#[must_use]
pub fn sample_model() -> ModelChoice {
    ModelChoice {
        provider: ProviderId::new("claude").expect("provider"),
        model: ModelId::new("opus").expect("model"),
        reasoning_effort: None,
    }
}
