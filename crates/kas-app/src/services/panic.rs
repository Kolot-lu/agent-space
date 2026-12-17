//! Device-wide panic: pause agents first, then stop all agent commands.

use super::{AgentService, CommandService};
use crate::AppResult;
use kas_domain::{Agent, Killer, ProjectId};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Reason recorded on every command killed by panic.
pub(crate) const PANIC_KILL_REASON: &str = "panic: all agent work stopped by the user";

/// Confirm-dialog snapshot before a panic.
#[derive(Debug, Clone)]
pub struct PanicPreview {
    /// Running (incl. starting) agent-owned commands.
    pub running_commands: u32,
    /// Queued agent-owned commands.
    pub queued_commands: u32,
    /// Live agents that would be paused.
    pub agents: Vec<Agent>,
    /// Distinct projects touched by those agents or commands, sorted.
    pub projects: Vec<ProjectId>,
}

/// Result of [`PanicService::panic`].
#[derive(Debug, Clone)]
pub struct PanicReport {
    /// Running commands killed.
    pub killed_commands: u32,
    /// Queued commands cancelled.
    pub cancelled_commands: u32,
    /// Agents successfully paused.
    pub paused: Vec<Agent>,
    /// Distinct projects touched, sorted.
    pub projects: Vec<ProjectId>,
    /// Short human failure texts (`name: pause failed: …`).
    pub failures: Vec<String>,
}

/// Pauses every pausable agent, then stops every agent-owned command on this device.
pub struct PanicService {
    agents: Arc<AgentService>,
    commands: Arc<CommandService>,
}

impl PanicService {
    /// Builds a shared service over the process-wide agent and command services.
    #[must_use]
    pub fn new(agents: Arc<AgentService>, commands: Arc<CommandService>) -> Arc<Self> {
        Arc::new(Self { agents, commands })
    }

    /// Counts and agents for the confirm dialog.
    ///
    /// # Errors
    /// Returns storage failures while listing pausable agents.
    pub async fn preview(&self) -> AppResult<PanicPreview> {
        let agents = self.agents.pausable().await?;
        let active = self.commands.active_by_project();
        let mut running_commands = 0u32;
        let mut queued_commands = 0u32;
        let mut projects = BTreeSet::new();
        for (project, running, queued) in &active {
            running_commands = running_commands.saturating_add(*running);
            queued_commands = queued_commands.saturating_add(*queued);
            if *running > 0 || *queued > 0 {
                projects.insert(*project);
            }
        }
        for agent in &agents {
            projects.insert(agent.project_id());
        }
        Ok(PanicPreview {
            running_commands,
            queued_commands,
            agents,
            projects: projects.into_iter().collect(),
        })
    }

    /// Pauses agents first, then stops commands (contract order). Logs a summary.
    pub async fn panic(&self) -> PanicReport {
        let pause = self.agents.pause_all().await;
        let stopped = self
            .commands
            .stop_all(Killer::User, PANIC_KILL_REASON.to_owned())
            .await;
        let mut projects = BTreeSet::new();
        for agent in &pause.paused {
            projects.insert(agent.project_id());
        }
        for run in stopped.cancelled.iter().chain(stopped.killed.iter()) {
            projects.insert(run.project());
        }
        let mut failures: Vec<String> = pause.failures.into_iter().map(|(_, text)| text).collect();
        for (id, err) in stopped.failures {
            failures.push(format!("command {id}: {err}"));
        }
        let report = PanicReport {
            killed_commands: u32::try_from(stopped.killed.len()).unwrap_or(u32::MAX),
            cancelled_commands: u32::try_from(stopped.cancelled.len()).unwrap_or(u32::MAX),
            paused: pause.paused,
            projects: projects.into_iter().collect(),
            failures,
        };
        tracing::warn!(
            killed = report.killed_commands,
            cancelled = report.cancelled_commands,
            paused = report.paused.len(),
            failures = report.failures.len(),
            "panic: all agent work stopped by the user"
        );
        report
    }
}
