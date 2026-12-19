//! Request, filter and dependency bundle for [`super::CommandService`].

use crate::EventBus;
use crate::ports::{
    AgentRepo, Clock, CommandRunner, IdGen, MessageDeliverer, ProgressParsers, ProjectRepo,
    SettingsRepo, SystemMonitor,
};
use kas_domain::{AgentId, CommandClass, ProjectId, WaitMode};
use std::path::PathBuf;
use std::sync::Arc;

/// What [`super::CommandService::run`] needs.
#[derive(Debug, Clone)]
pub struct RunCommandRequest {
    /// Owning project.
    pub project: ProjectId,
    /// Owning agent, if any (`None` when started from the UI).
    pub agent: Option<AgentId>,
    /// Argument vector including the program.
    pub argv: Vec<String>,
    /// Working directory; `None` → agent workspace or project root.
    pub cwd: Option<PathBuf>,
    /// Optional class override; `None` → [`kas_domain::classify_command`].
    pub class: Option<CommandClass>,
    /// How the caller waits for completion.
    pub wait: WaitMode,
    /// Extra environment bindings for the process.
    pub env: Vec<(String, String)>,
}

/// Filter for [`super::CommandService::list`].
#[derive(Debug, Clone, Copy, Default)]
pub struct CommandFilter {
    /// Restrict to one project.
    pub project: Option<ProjectId>,
    /// Restrict to one agent.
    pub agent: Option<AgentId>,
    /// When true, include the last finished runs kept in memory.
    pub include_finished: bool,
}

/// Ports [`super::CommandService`] needs.
#[derive(Clone)]
pub struct CommandDeps {
    /// Process spawner.
    pub runner: Arc<dyn CommandRunner>,
    /// Machine load sampler.
    pub monitor: Arc<dyn SystemMonitor>,
    /// Progress parser registry.
    pub parsers: Arc<dyn ProgressParsers>,
    /// Clock for timestamps and duration.
    pub clock: Arc<dyn Clock>,
    /// Id generator for new runs.
    pub ids: Arc<dyn IdGen>,
    /// Application event bus.
    pub bus: Arc<dyn EventBus>,
    /// Prompt delivery into live agent sessions.
    pub deliverer: Arc<dyn MessageDeliverer>,
    /// Agent persistence (workspace path, existence for notify).
    pub agents: Arc<dyn AgentRepo>,
    /// Project persistence (root path for cwd defaults).
    pub projects: Arc<dyn ProjectRepo>,
    /// Persists admission / memory-guard limits across restarts.
    pub settings: Arc<dyn SettingsRepo>,
    /// Project storage used to redirect command temp files. `None` in tests that skip the zone.
    pub storage: Option<Arc<crate::services::StorageService>>,
}
