//! Pause, resume and device-wide [`AgentService::pause_all`].

use super::{AgentService, PauseAll};
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{Agent, AgentCommand, AgentId, AgentStatus};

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
        let mut agent = self.load_scoped_agent(scope, id).await?;
        if matches!(agent.status(), AgentStatus::Asleep) {
            return Err(AppError::Validation("agent is asleep".to_owned()));
        }
        let session = self.require_session(id)?;
        let turn_live = matches!(
            agent.status(),
            AgentStatus::Running
                | AgentStatus::WaitingPermission
                | AgentStatus::WaitingLimit { .. }
        );
        agent.apply(AgentCommand::Pause)?;
        agent = self.save_agent(agent).await?;
        if matches!(agent.status(), AgentStatus::Paused) {
            if turn_live {
                session.cancel().await?;
            }
            return Ok(agent);
        }
        session.cancel().await?;
        agent.apply(AgentCommand::PauseCompleted)?;
        self.save_agent(agent).await
    }

    /// Resumes a paused agent to [`AgentStatus::Running`] without prompting, or starts a
    /// stopped or failed one again like a sleeping agent: it reloads its session when it can
    /// and gets its waiting mail. With the session cap full it is queued.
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
            agent.apply(AgentCommand::Suspend)?;
            self.save_agent(agent).await?;
            return self.wake(scope, id).await;
        }
        agent.apply(AgentCommand::Resume)?;
        self.save_agent(agent).await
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
