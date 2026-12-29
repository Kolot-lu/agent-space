//! Close the session of an idle agent (sleep) while keeping its history and workspace.

use super::AgentService;
use crate::{AppEvent, AppResult, ProjectScope};
use kas_domain::{Agent, AgentCommand, AgentEventKind, AgentId, AgentStatus, SleepReason};

impl AgentService {
    /// Puts an idle agent to sleep on request (UI "Sleep now", coordinator `sleep_agent`).
    ///
    /// `Idle` → [`AgentStatus::Asleep`]; a `WaitingLimit` agent only loses its session.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] for a missing agent or one outside `scope`,
    /// [`crate::AppError::Domain`] when the agent is neither idle nor waiting on a limit with a
    /// live session, or storage / provider failures.
    pub async fn sleep(&self, scope: ProjectScope, id: AgentId) -> AppResult<Agent> {
        let agent = self.load_scoped_agent(scope, id).await?;
        if !self.sleep_if_idle(id, SleepReason::Manual).await? {
            return Err(super::queue::invalid_command(&agent, "sleep"));
        }
        self.load_agent(id).await
    }

    /// Closes the session when the agent is still idle (or waiting on a limit) and starts
    /// queued agents in the freed slot. Returns whether a session was closed. A busy agent is
    /// left alone (`Ok(false)`).
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] for a missing agent, or storage / MCP failures.
    pub async fn sleep_if_idle(&self, id: AgentId, reason: SleepReason) -> AppResult<bool> {
        let gate = self.liveness.session_lock(id);
        let closed = {
            let _held = gate.lock().await;
            self.close_idle_locked(id, reason).await?
        };
        if closed {
            self.pump_queue().await;
        }
        Ok(closed)
    }

    /// Sleep body; the caller holds `id`'s session lock.
    pub(super) async fn close_idle_locked(
        &self,
        id: AgentId,
        reason: SleepReason,
    ) -> AppResult<bool> {
        let agent = self.load_agent(id).await?;
        let idle = matches!(agent.status(), AgentStatus::Idle);
        if !idle && !matches!(agent.status(), AgentStatus::WaitingLimit { .. }) {
            return Ok(false);
        }
        let session = self.take_session(id);
        if session.is_none() && !idle {
            return Ok(false);
        }
        if let Some(session) = session {
            if let Err(err) = session.close().await {
                tracing::warn!(agent_id = %id, %err, "closing an idle session failed");
            }
            self.deps.mcp.revoke(id)?;
        }
        if idle {
            self.update_agent(id, |agent| {
                // A session that failed while it was closed keeps its failure.
                if matches!(agent.status(), AgentStatus::Idle) {
                    agent.apply(AgentCommand::Sleep)?;
                }
                Ok(())
            })
            .await?;
        }
        self.append_event(id, AgentEventKind::SessionClosed { reason })
            .await;
        self.publish_slots();
        Ok(true)
    }

    /// Appends a timeline event and publishes it; failures are logged.
    pub(super) async fn append_event(&self, agent: AgentId, kind: AgentEventKind) {
        let at = self.deps.clock.now();
        match self.deps.event_log.append(agent, at, kind).await {
            Ok(event) => self
                .deps
                .bus
                .publish(AppEvent::AgentEventAppended { event }),
            Err(err) => tracing::warn!(agent_id = %agent, %err, "could not record session event"),
        }
    }

    /// Tells listeners that live sessions, the cap or the queue changed.
    pub(super) fn publish_slots(&self) {
        self.deps.bus.publish(AppEvent::SessionSlotsChanged);
    }
}
