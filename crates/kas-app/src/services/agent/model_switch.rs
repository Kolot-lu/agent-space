//! Live model and reasoning-effort switch for one agent.

use super::{AgentService, session_from_map};
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{Agent, AgentId, ModelChoice};

impl AgentService {
    /// Switches an agent's model (and reasoning effort) for its next prompts.
    ///
    /// The live session is switched first, so a provider that cannot do it live leaves the
    /// stored choice untouched and the error reaches the caller. Without a live session the
    /// choice is only stored and used at the next launch (`spawn` / `restart` read
    /// [`Agent::model`]). The caller validates `choice` against the provider catalog.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] for a missing agent, [`AppError::Validation`] when the
    /// provider differs from the agent's or cannot switch live, or storage / provider failures.
    pub async fn set_model(
        &self,
        scope: ProjectScope,
        id: AgentId,
        choice: ModelChoice,
    ) -> AppResult<Agent> {
        let mut agent = self.load_scoped_agent(scope, id).await?;
        if agent.model().provider != choice.provider {
            return Err(AppError::Validation(format!(
                "agent uses provider `{}`, not `{}`",
                agent.model().provider,
                choice.provider
            )));
        }
        if let Some(session) = session_from_map(&self.sessions, id) {
            session.set_model(&choice).await?;
        }
        agent.set_model(choice);
        self.save_agent(agent).await
    }
}
