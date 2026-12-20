//! Resume an agent after a provider limit clears.

use super::AgentService;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{Agent, AgentCommand, AgentId, AgentStatus};

impl AgentService {
    /// Resumes an agent that was waiting on a provider limit.
    ///
    /// With a live session: applies [`AgentCommand::LimitReset`], saves, then prompts.
    /// Without one (daemon restart): applies [`AgentCommand::Stop`], [`Self::restart`], then
    /// prompts. Resume failures mark the agent [`AgentStatus::Failed`].
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when missing, [`AppError::Domain`] when not
    /// [`AgentStatus::WaitingLimit`], or provider/runtime failures from restart/prompt.
    pub async fn resume_after_limit(&self, id: AgentId, prompt: String) -> AppResult<Agent> {
        let agent = self.load_agent(id).await?;
        if !matches!(agent.status(), AgentStatus::WaitingLimit { .. }) {
            return Err(AppError::Domain(
                kas_domain::DomainError::InvalidTransition {
                    machine: "agent",
                    from: agent.status().name(),
                    command: "limit_reset",
                },
            ));
        }
        let has_session = super::session_from_map(&self.sessions, id).is_some();
        if has_session {
            self.resume_limit_with_session(id, prompt).await
        } else {
            self.resume_limit_without_session(id, prompt).await
        }
    }

    async fn resume_limit_with_session(&self, id: AgentId, prompt: String) -> AppResult<Agent> {
        let mut agent = self.load_agent(id).await?;
        if let Err(err) = agent.apply(AgentCommand::LimitReset) {
            return Err(AppError::Domain(err));
        }
        let agent = self.save_agent(agent).await?;
        if let Err(err) = self
            .send_input(ProjectScope::Project(agent.project_id()), id, prompt)
            .await
        {
            return self.fail_limit_resume(id, err).await;
        }
        Ok(agent)
    }

    async fn resume_limit_without_session(&self, id: AgentId, prompt: String) -> AppResult<Agent> {
        let mut agent = self.load_agent(id).await?;
        if let Err(err) = agent.apply(AgentCommand::Stop) {
            return Err(AppError::Domain(err));
        }
        self.save_agent(agent).await?;
        if let Err(err) = self.restart(id).await {
            return self.fail_limit_resume(id, err).await;
        }
        let resumed = self.load_agent(id).await?;
        if let Err(err) = self
            .send_input(ProjectScope::Project(resumed.project_id()), id, prompt)
            .await
        {
            return self.fail_limit_resume(id, err).await;
        }
        self.load_agent(id).await
    }

    async fn fail_limit_resume(&self, id: AgentId, err: AppError) -> AppResult<Agent> {
        let reason = format!("limit reset, but the session could not be resumed: {err}");
        let mut agent = self.load_agent(id).await?;
        if let Err(domain_err) = agent.apply(AgentCommand::Fail {
            reason: reason.clone(),
        }) {
            return Err(AppError::Domain(domain_err));
        }
        let _ = self.save_agent(agent).await?;
        if let Some(reports) = self.reports()
            && let Err(report_err) = reports.agent_failed(id, reason, false).await
        {
            tracing::warn!(agent_id = %id, %report_err, "agent failure report failed");
        }
        Err(err)
    }
}
