//! The start queue: pump it when slots free up, wake on request, start a queued agent now.

use super::AgentService;
use super::slots::Queued;
use super::wake::{Admission, needs_start};
use crate::ports::{QueuedKind, QueuedStartView};
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{Agent, AgentId, AgentKind, AgentStatus};
use std::sync::Arc;
use time::OffsetDateTime;

impl AgentService {
    /// Starts queued agents while the cap leaves room (evicting long-idle workers when it is
    /// full). Failures are logged; one never blocks the rest.
    /// While draining nothing starts: the queue waits for the drain to end.
    pub async fn pump_queue(&self) {
        if self.is_draining() {
            return;
        }
        loop {
            let Some(id) = super::lock(&self.slots).front() else {
                return;
            };
            let agent = match self.load_agent(id).await {
                Ok(agent) if needs_start(agent.status()) => agent,
                Ok(_) | Err(AppError::NotFound { .. }) => {
                    super::lock(&self.slots).remove(id);
                    self.publish_slots();
                    continue;
                }
                Err(err) => {
                    tracing::warn!(agent_id = %id, %err, "start queue: could not load agent");
                    return;
                }
            };
            if !self.reserve_for_queued(&agent).await {
                return;
            }
            let Some(entry) = super::lock(&self.slots).remove(id) else {
                super::lock(&self.slots).release(id);
                continue;
            };
            if let Err(err) = self.start_queued(entry).await {
                tracing::warn!(agent_id = %id, %err, "queued agent did not start");
            }
        }
    }

    async fn reserve_for_queued(&self, agent: &Agent) -> bool {
        let id = agent.id();
        if agent.kind() == AgentKind::Coordinator || self.try_reserve(id) {
            super::lock(&self.slots).reserve(id);
            return true;
        }
        match self.evict_one(id).await {
            Ok(true) => self.try_reserve(id),
            Ok(false) => false,
            Err(err) => {
                tracing::warn!(agent_id = %id, %err, "start queue: eviction failed");
                false
            }
        }
    }

    /// Starts a dequeued agent that holds a reserved slot, then sends its pending prompt or
    /// delivers its mail.
    async fn start_queued(&self, entry: Queued) -> AppResult<()> {
        let id = entry.agent;
        let gate = self.liveness.session_lock(id);
        let started = {
            let _held = gate.lock().await;
            let agent = match self.load_agent(id).await {
                Ok(agent) if needs_start(agent.status()) => agent,
                other => {
                    super::lock(&self.slots).release(id);
                    return other.map(|_| ());
                }
            };
            self.start_admitted(agent).await?
        };
        match entry.prompt {
            Some(prompt) => {
                let prompt = if started.fresh {
                    self.with_fresh_context(id, prompt).await
                } else {
                    prompt
                };
                self.prompt_session(id, prompt, entry.user).await?;
            }
            None => self.after_wake_without_prompt(id, started.fresh).await,
        }
        Ok(())
    }

    /// A woken agent with nothing to say: the state block for a fresh session, then its mail.
    pub(super) async fn after_wake_without_prompt(&self, id: AgentId, fresh: bool) {
        if fresh {
            self.post_resume_state(id).await;
        }
        if let Err(err) = self.mailbox.deliver_pending(id).await {
            tracing::warn!(agent_id = %id, %err, "mail after wake failed");
        }
    }

    /// Starts the session of an asleep agent without a prompt (UI "Wake now"). When the cap is
    /// full the agent is queued and returned unchanged.
    ///
    /// # Errors
    /// [`AppError::NotFound`], [`AppError::Domain`] when the agent is not asleep,
    /// [`AppError::Busy`] during an update, or provider failures (the agent is then stopped).
    pub async fn wake(&self, scope: ProjectScope, id: AgentId) -> AppResult<Agent> {
        self.refuse_while_draining(Some(id))?;
        let agent = self.load_scoped_agent(scope, id).await?;
        if !matches!(agent.status(), AgentStatus::Asleep) {
            return Err(invalid_command(&agent, "start"));
        }
        let gate = self.liveness.session_lock(id);
        let started = {
            let _held = gate.lock().await;
            let agent = self.load_agent(id).await?;
            match self
                .admit(&agent, QueuedKind::Wake, true, None, true)
                .await?
            {
                Admission::Queued(_) => return Ok(agent),
                Admission::Admitted => self.start_admitted(agent).await?,
            }
        };
        self.after_wake_without_prompt(id, started.fresh).await;
        self.load_agent(id).await
    }

    /// Starts a queued agent now, over the cap (UI "Start now").
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the agent is missing, outside `scope` or not queued;
    /// [`AppError::Busy`] during an update; provider failures.
    pub async fn start_queued_now(&self, scope: ProjectScope, id: AgentId) -> AppResult<Agent> {
        self.refuse_while_draining(Some(id))?;
        self.load_scoped_agent(scope, id).await?;
        let entry = {
            let mut slots = super::lock(&self.slots);
            let entry = slots.remove(id).ok_or_else(|| AppError::NotFound {
                entity: "queued_start",
                id: id.to_string(),
            })?;
            slots.reserve(id);
            entry
        };
        self.publish_slots();
        self.start_queued(entry).await?;
        self.load_agent(id).await
    }

    /// Drops `id` from the start queue (stop or delete). Returns whether it was queued.
    pub(super) fn dequeue(&self, id: AgentId) -> bool {
        let removed = super::lock(&self.slots).remove(id).is_some();
        if removed {
            self.publish_slots();
        }
        removed
    }

    /// Sets the live-session cap (from the session policy).
    pub fn set_live_cap(&self, cap: u32) {
        super::lock(&self.slots).set_cap(cap);
        self.publish_slots();
    }

    /// Live count, cap and queued starts.
    #[must_use]
    pub fn slots_snapshot(&self) -> (u32, u32, Vec<QueuedStartView>) {
        let sessions = self.live_process_count();
        let slots = super::lock(&self.slots);
        (slots.live(sessions), slots.cap(), slots.queued_views())
    }

    /// Idle agents (`Idle` or `WaitingLimit`) and since when.
    #[must_use]
    pub fn idle_since(&self) -> Vec<(AgentId, OffsetDateTime)> {
        self.liveness.idle_since()
    }

    /// Whether `id` has a live session.
    #[must_use]
    pub fn has_live_session(&self, id: AgentId) -> bool {
        super::session_from_map(&self.sessions, id).is_some()
    }

    /// Binds the preview service: agents with a preview server are never slept automatically.
    pub fn bind_preview(&self, preview: &Arc<crate::services::PreviewService>) {
        *super::lock(&self.preview) = Some(Arc::downgrade(preview));
    }
}

/// `InvalidTransition` for `command` from the agent's current status.
pub(super) fn invalid_command(agent: &Agent, command: &'static str) -> AppError {
    AppError::Domain(kas_domain::DomainError::InvalidTransition {
        machine: "agent",
        from: agent.status().name(),
        command,
    })
}
