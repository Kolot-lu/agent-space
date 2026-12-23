//! Daemon-start recovery: stop in-flight agents, put idle ones to sleep, re-queue spawns.

use super::AgentService;
use crate::AppResult;
use crate::ports::QueuedKind;
use kas_domain::{Agent, AgentCommand, AgentStatus};

impl AgentService {
    /// Loads all agents; for each in a live/in-flight status, applies [`AgentCommand::Stop`]
    /// (via [`Agent::apply`]), keeps `session_id` and worktree, saves, and publishes
    /// [`crate::AppEvent::AgentSaved`]. `Idle` rows go to sleep (no session survived) and
    /// queued spawns (`Created` with a workspace) are queued again; [`Self::pump_queue`] starts
    /// them once providers are ready. Returns the agents whose status changed.
    ///
    /// Intended for a single call at daemon startup after a crash or reboot.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Domain`] if `Stop` is invalid for a recovered status, or storage
    /// failures while listing or saving.
    pub async fn recover_after_crash(&self) -> AppResult<Vec<Agent>> {
        let projects = self.deps.projects.list().await?;
        let mut recovered = Vec::new();
        for project in projects {
            let agents = self.deps.agents.list_by_project(project.id()).await?;
            for mut agent in agents {
                match agent.status() {
                    AgentStatus::Idle => recovered.push(self.sleep_after_restart(agent).await?),
                    AgentStatus::Created if agent.workspace().is_some() => {
                        self.enqueue(&agent, QueuedKind::Spawn, false, None);
                    }
                    status if needs_crash_recovery(status) => {
                        agent.apply(AgentCommand::Stop)?;
                        recovered.push(self.save_agent(agent).await?);
                    }
                    _ => {}
                }
            }
        }
        Ok(recovered)
    }
}

fn needs_crash_recovery(status: &AgentStatus) -> bool {
    matches!(
        status,
        AgentStatus::Starting
            | AgentStatus::Running
            | AgentStatus::Pausing
            | AgentStatus::WaitingPermission
    )
}
