//! Live model and reasoning-effort switch for one agent.

use super::{AgentService, session_from_map};
use crate::{AppError, AppResult, ProjectScope, SettingsService};
use kas_domain::{Agent, AgentId, ModelChoice, ModelId, ReasoningEffort};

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
        let agent = self.load_scoped_agent(scope, id).await?;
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
        self.update_agent(id, move |agent| {
            agent.set_model(choice);
            Ok(())
        })
        .await
    }

    /// Validates `model` / `reasoning_effort` against the agent provider's catalog, then
    /// switches as [`Self::set_model`] does. Shared by the UI command and the MCP tool.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] for an unknown model or effort or a provider that
    /// cannot switch live, [`AppError::NotFound`] for a missing agent, or the failures of
    /// [`Self::set_model`].
    pub async fn switch_model(
        &self,
        settings: &SettingsService,
        scope: ProjectScope,
        id: AgentId,
        model: String,
        reasoning_effort: Option<String>,
    ) -> AppResult<Agent> {
        let current = self.load_scoped_agent(scope, id).await?;
        let requested = ModelChoice {
            provider: current.model().provider.clone(),
            model: ModelId::new(model)?,
            reasoning_effort: reasoning_effort.map(ReasoningEffort::new).transpose()?,
        };
        let choice = settings.canonical_model(&requested).await?;
        self.set_model(scope, id, choice).await
    }
}
