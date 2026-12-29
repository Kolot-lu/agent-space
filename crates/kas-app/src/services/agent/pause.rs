//! Pause, resume and device-wide [`AgentService::pause_all`].
//!
//! A paused agent goes on when it is resumed or the user writes to it. Mail and input from
//! other agents wait until then.

use super::permissions::close_pending;
use super::{AgentService, PauseAll};
use crate::ports::PromptInput;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{Agent, AgentCommand, AgentEventKind, AgentId, AgentStatus, SleepReason};
use std::sync::Arc;
use std::time::Duration;

/// What a resumed agent is told when nothing else waits for it.
const RESUME_PROMPT: &str = "You were paused and are resumed now. Go on with what you were doing.";

/// How long going on waits for the turn the pause cancelled, before it gives up on the
/// session.
const CANCEL_LIMIT: Duration = Duration::from_secs(10);

impl AgentService {
    /// Cancels the live turn and moves Running/WaitingPermission → Pausing → Paused.
    ///
    /// [`AgentStatus::WaitingLimit`] applies [`AgentCommand::Pause`] straight to
    /// [`AgentStatus::Paused`] (no `PauseCompleted`). A session cancel runs only while a turn
    /// was live before the pause.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`], [`AppError::Domain`], or provider failures.
    pub async fn pause(&self, scope: ProjectScope, id: AgentId) -> AppResult<Agent> {
        // Held to the end: input waits for the pause instead of meeting a half-made one.
        let gate = self.liveness.session_lock(id);
        let _held = gate.lock().await;
        let agent = self.load_scoped_agent(scope, id).await?;
        if matches!(agent.status(), AgentStatus::Asleep) {
            return Err(AppError::Validation("agent is asleep".to_owned()));
        }
        let session = self.require_session(id)?;
        let liveness = Arc::clone(&self.liveness);
        let agent = self
            .update_agent(id, move |agent| {
                agent.apply(AgentCommand::Pause)?;
                // Noted before the new status can be read: only a running turn is cancelled.
                if matches!(agent.status(), AgentStatus::Pausing) {
                    liveness.expect_cancelled_turn(agent.id());
                }
                Ok(())
            })
            .await?;
        if matches!(agent.status(), AgentStatus::Paused) {
            session.cancel().await?;
            close_pending(&self.deps, &[id]).await?;
            return Ok(agent);
        }
        if let Err(err) = session.cancel().await {
            self.liveness.cancelled_turn_ended(id);
            return Err(err);
        }
        // Cancelling the turn answered what it asked.
        close_pending(&self.deps, &[id]).await?;
        self.update_agent(id, |agent| {
            // A session that failed while it was cancelled keeps its failure.
            if matches!(agent.status(), AgentStatus::Pausing) {
                agent.apply(AgentCommand::PauseCompleted)?;
            }
            Ok(())
        })
        .await
    }

    /// Makes a paused agent go on: it gets its queued prompts and held mail, or is told to
    /// continue when nothing waits. Starts a stopped or failed one again like a sleeping
    /// agent: it reloads its session when it can and gets its waiting mail. Without a live
    /// session and with the session cap full, the agent is queued.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`], [`AppError::Domain`], or provider failures of the
    /// start.
    pub async fn resume(&self, scope: ProjectScope, id: AgentId) -> AppResult<Agent> {
        self.refuse_while_draining(Some(id))?;
        let mut agent = self.load_scoped_agent(scope, id).await?;
        if matches!(
            agent.status(),
            AgentStatus::Stopped | AgentStatus::Failed { .. }
        ) && agent.workspace().is_some()
        {
            self.update_agent(id, |agent| agent.apply(AgentCommand::Suspend))
                .await?;
            return self.wake(scope, id).await;
        }
        if matches!(agent.status(), AgentStatus::Paused) {
            self.go_on(id).await?;
            return self.load_agent(id).await;
        }
        // Any other status refuses.
        agent.apply(AgentCommand::Resume)?;
        Ok(agent)
    }

    async fn go_on(&self, id: AgentId) -> AppResult<()> {
        if !self.unpause(id).await? || self.drain_prompt_queue(id).await?.is_some() {
            return Ok(());
        }
        if self.send_held_mail(id).await? {
            return Ok(());
        }
        self.prompt_session(id, PromptInput::text(RESUME_PROMPT), true)
            .await
            .map(|_| ())
    }

    /// Sends the mail that waited while the agent was paused. `true` when some goes out, now
    /// or once the agent gets a slot.
    async fn send_held_mail(&self, id: AgentId) -> AppResult<bool> {
        let waiting = self.mailbox.inbox(id, true).await?.len();
        if waiting == 0 {
            return Ok(false);
        }
        let agent = self.load_agent(id).await?;
        if matches!(agent.status(), AgentStatus::Asleep) {
            self.wake(ProjectScope::Project(agent.project_id()), id)
                .await?;
            if super::lock(&self.slots).is_queued(id) {
                return Ok(true);
            }
        } else if let Err(err) = self.mailbox.deliver_pending(id).await {
            tracing::warn!(agent_id = %id, %err, "held mail after a resume failed");
        }
        Ok(self.mailbox.inbox(id, true).await?.len() < waiting)
    }

    /// Makes a paused agent ready for input: idle on its live session, or asleep without one
    /// so that the next prompt starts it. `false` when it was not paused.
    pub(super) async fn unpause(&self, id: AgentId) -> AppResult<bool> {
        let gate = self.liveness.session_lock(id);
        let _held = gate.lock().await;
        if !matches!(self.load_agent(id).await?.status(), AgentStatus::Paused) {
            return Ok(false);
        }
        // A prompt before the cancelled turn has ended would be refused.
        let stuck = match self.liveness.cancelled_turn(id) {
            Some(mut ended) => tokio::time::timeout(CANCEL_LIMIT, ended.changed())
                .await
                .is_err(),
            None => false,
        };
        // Read again: the session may have failed meanwhile.
        if !matches!(self.load_agent(id).await?.status(), AgentStatus::Paused) {
            return Ok(false);
        }
        let dropped = if stuck { self.take_session(id) } else { None };
        let command = if super::session_from_map(&self.sessions, id).is_some() {
            AgentCommand::Resume
        } else {
            AgentCommand::Suspend
        };
        // Saved first: the closing session's exit is then not taken for a crash.
        self.update_agent(id, move |agent| agent.apply(command))
            .await?;
        if let Some(session) = dropped {
            tracing::warn!(agent_id = %id, "the cancelled turn did not end; closing the session");
            if let Err(err) = session.close().await {
                tracing::warn!(agent_id = %id, %err, "closing a stuck session failed");
            }
            self.deps.mcp.revoke(id)?;
            // The user's Stop did not end the turn, so this closes the session for them.
            self.append_event(
                id,
                AgentEventKind::SessionClosed {
                    reason: SleepReason::Manual,
                },
            )
            .await;
            self.publish_slots();
        }
        Ok(true)
    }

    /// Live agents whose status allows [`AgentCommand::Pause`] (for the panic preview).
    ///
    /// # Errors
    /// Returns storage failures while loading agents (missing rows are skipped).
    pub async fn pausable(&self) -> AppResult<Vec<Agent>> {
        let ids = self.live_session_ids();
        let mut out = Vec::new();
        for id in ids {
            match self.load_agent(id).await {
                Ok(agent) if status_allows_pause(agent.status()) => out.push(agent),
                Ok(_) | Err(AppError::NotFound { .. }) => {}
                Err(err) => return Err(err),
            }
        }
        Ok(out)
    }

    /// Pauses every pausable live agent; one failure never stops the rest.
    pub async fn pause_all(&self) -> PauseAll {
        let candidates = match self.pausable().await {
            Ok(agents) => agents,
            Err(err) => {
                tracing::warn!(%err, "pause_all: could not list pausable agents");
                Vec::new()
            }
        };
        let mut paused = Vec::new();
        let mut failures = Vec::new();
        for agent in candidates {
            let id = agent.id();
            let name = agent.name().to_string();
            match self
                .pause(ProjectScope::Project(agent.project_id()), id)
                .await
            {
                Ok(agent) => paused.push(agent),
                Err(err) => failures.push((id, format!("{name}: pause failed: {err}"))),
            }
        }
        PauseAll { paused, failures }
    }
}

/// Whether [`AgentCommand::Pause`] is valid for `status`.
fn status_allows_pause(status: &AgentStatus) -> bool {
    matches!(
        status,
        AgentStatus::Running | AgentStatus::WaitingPermission | AgentStatus::WaitingLimit { .. }
    )
}
