//! Request, filter and dependency bundle for [`super::CommandService`].

use crate::EventBus;
use crate::ports::{
    AgentRepo, Clock, CommandHistoryRepo, CommandJournalRepo, CommandRunner, IdGen,
    MessageDeliverer, OutputBytesRepo, ProgressParsers, ProjectRepo, RunLogStore, SettingsRepo,
    SystemMonitor,
};
use crate::services::secrets::ResolvedSecrets;
use kas_domain::{AgentId, CommandClass, ProjectId, TaskId, WaitMode};
use std::path::PathBuf;
use std::sync::Arc;

/// What [`super::CommandService::run`] needs.
#[derive(Clone)]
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
    /// Granted secret values injected after `env`. [`Debug`] prints names only.
    pub secrets: ResolvedSecrets,
    /// The task the agent works on, recorded on the run (`None` for the UI or no task).
    pub task: Option<TaskId>,
    /// One line on what the command is for; cut to one short line when recorded.
    pub description: Option<String>,
}

impl RunCommandRequest {
    /// A detached run of `argv` for `project`, with no agent, folder, class, secrets, task or
    /// description: set the few fields a caller has with `..RunCommandRequest::new(..)`.
    #[must_use]
    pub fn new(project: ProjectId, argv: Vec<String>) -> Self {
        Self {
            project,
            agent: None,
            argv,
            cwd: None,
            class: None,
            wait: WaitMode::Detached,
            env: Vec::new(),
            secrets: ResolvedSecrets::empty(),
            task: None,
            description: None,
        }
    }
}

impl std::fmt::Debug for RunCommandRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RunCommandRequest")
            .field("project", &self.project)
            .field("agent", &self.agent)
            .field("argv", &self.argv)
            .field("cwd", &self.cwd)
            .field("class", &self.class)
            .field("wait", &self.wait)
            .field(
                "env",
                &self.env.iter().map(|(key, _)| key).collect::<Vec<_>>(),
            )
            .field("secrets", &self.secrets)
            .field("task", &self.task)
            .field("description", &self.description)
            .finish()
    }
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
    /// Full masked output on disk. `None` skips persistence (ring buffer only).
    pub run_logs: Option<Arc<dyn RunLogStore>>,
    /// Per-run raw/delivered byte counters. `None` skips measurement.
    pub output_bytes: Option<Arc<dyn OutputBytesRepo>>,
    /// Runs without a result, kept over a restart. `None`: a restart forgets them.
    pub journal: Option<Arc<dyn CommandJournalRepo>>,
    /// What past runs cost. `None`: no command is known to be light.
    pub history: Option<Arc<dyn CommandHistoryRepo>>,
}
