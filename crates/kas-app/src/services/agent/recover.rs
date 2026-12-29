//! Daemon stop and start: agents the daemon cut off sleep instead of stopping.

use super::AgentService;
use super::drain::is_busy_status;
use super::permissions::close_pending;
use crate::AppResult;
use crate::ports::QueuedKind;
use kas_domain::{Agent, AgentCommand, AgentEventKind, AgentId, AgentStatus, SleepReason};
use std::time::Duration;

/// How long a stopping daemon waits for agent sessions to close by themselves.
const CLOSE_LIMIT: Duration = Duration::from_secs(5);

impl AgentService {
    /// Loads all agents; each in a live/in-flight status goes to sleep, keeping `session_id`
    /// and worktree, so the next message wakes it (without a workspace it cannot wake and is
    /// stopped). `Stopped` agents stay stopped. `Idle` rows go to sleep too and
    /// queued spawns (`Created` with a workspace) are queued again; [`Self::pump_queue`] starts
    /// them once providers are ready. Returns the agents whose status changed.
    ///
    /// Intended for a single call at daemon startup after a crash or reboot.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Domain`] on an invalid transition of a recovered status, or
    /// storage failures while listing or saving.
    pub async fn recover_after_crash(&self) -> AppResult<Vec<Agent>> {
        let projects = self.deps.projects.list().await?;
        let mut recovered = Vec::new();
        for project in projects {
            let agents = self.deps.agents.list_by_project(project.id()).await?;
            // No session survived the restart, so no request still has someone waiting.
            let ids: Vec<AgentId> = agents.iter().map(Agent::id).collect();
            close_pending(&self.deps, &ids).await?;
            for agent in agents {
                match agent.status() {
                    AgentStatus::Idle => recovered.push(self.cut_off(agent).await?),
                    AgentStatus::Created if agent.workspace().is_some() => {
                        self.enqueue(&agent, QueuedKind::Spawn, false, None);
                    }
                    status if is_busy_status(status) => {
                        recovered.push(self.cut_off(agent).await?);
                    }
                    _ => {}
                }
            }
        }
        Ok(recovered)
    }

    /// Closes every session because the daemon stops. Agents that were idle or busy go to
    /// sleep and wake on their next message after the next start; other statuses are kept.
    /// Nothing starts afterwards. Failures are logged; one never blocks the rest.
    pub async fn suspend_all(&self) {
        let busy = self.begin_drain().await.unwrap_or_else(|err| {
            tracing::warn!(%err, "could not list busy agents before the daemon stops");
            Vec::new()
        });
        let mut ids = self.live_session_ids();
        ids.extend(busy);
        ids.sort_unstable();
        ids.dedup();
        // Every status is saved before the first session closes: a session that ends is then
        // not taken for a crash, and a slow one cannot keep the others from being saved.
        for id in &ids {
            if let Err(err) = self.suspend(*id).await {
                tracing::warn!(agent_id = %id, %err, "suspend before the daemon stops failed");
            }
        }
        let mut closing = tokio::task::JoinSet::new();
        for id in ids {
            if let Some(session) = self.take_session(id) {
                closing.spawn(async move { session.close().await });
            }
            if let Err(err) = self.deps.mcp.revoke(id) {
                tracing::warn!(agent_id = %id, %err, "revoke before the daemon stops failed");
            }
        }
        let closed = async { while closing.join_next().await.is_some() {} };
        if tokio::time::timeout(CLOSE_LIMIT, closed).await.is_err() {
            tracing::warn!("some agent sessions did not close in time; their processes are killed");
        }
    }

    async fn suspend(&self, id: AgentId) -> AppResult<()> {
        close_pending(&self.deps, &[id]).await?;
        let agent = self.load_agent(id).await?;
        if matches!(agent.status(), AgentStatus::Idle) || is_busy_status(agent.status()) {
            self.cut_off(agent).await?;
        }
        Ok(())
    }

    /// Records that the daemon took an agent's session away.
    async fn cut_off(&self, agent: Agent) -> AppResult<Agent> {
        let saved = self
            .update_agent(agent.id(), |agent| {
                // Without a working directory there is nothing to wake it into.
                let lost =
                    agent.workspace().is_none() && !matches!(agent.status(), AgentStatus::Idle);
                agent.apply(if lost {
                    AgentCommand::Stop
                } else {
                    AgentCommand::Suspend
                })
            })
            .await?;
        if matches!(saved.status(), AgentStatus::Stopped) {
            return Ok(saved);
        }
        self.append_event(
            saved.id(),
            AgentEventKind::SessionClosed {
                reason: SleepReason::DaemonRestart,
            },
        )
        .await;
        Ok(saved)
    }
}
