//! User-presence check and one-shot grants for secret reveal and allow-once.

use super::SecretsService;
use crate::ports::{UserPresence, UserPresenceOutcome};
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{AgentId, Secret, SecretId, SecretValue};
use std::sync::Arc;

/// Presence that never authenticates. Used until compose attaches a runtime adapter.
pub(crate) struct UnavailablePresence;

#[async_trait::async_trait]
impl UserPresence for UnavailablePresence {
    async fn confirm(&self, _reason: &str) -> AppResult<UserPresenceOutcome> {
        Ok(UserPresenceOutcome::Unavailable)
    }
}

impl SecretsService {
    /// Attaches the OS presence check used by [`Self::reveal`].
    #[must_use]
    pub fn with_presence(mut self, presence: Arc<dyn UserPresence>) -> Self {
        self.presence = presence;
        self
    }

    /// Returns the vault value after a successful user-presence check.
    ///
    /// The value is never published on the event bus.
    ///
    /// # Errors
    /// Not-found, missing vault value, refused authentication, or no presence method.
    pub async fn reveal(&self, scope: ProjectScope, id: SecretId) -> AppResult<SecretValue> {
        let secret = scope.check(self.require_secret(id).await?)?;
        self.confirm_presence(&format!("Reveal secret {}", secret.name()))
            .await?;
        self.read_value(&secret)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "secret value",
                id: format!("value for secret {}", secret.name()),
            })
    }

    /// Grants `(agent, secret)` for the next successful resolve. Not persisted.
    ///
    /// # Errors
    /// Missing project, agent or secret, or a foreign project.
    pub async fn allow_once(
        &self,
        project: kas_domain::ProjectId,
        agent: AgentId,
        secret: SecretId,
    ) -> AppResult<()> {
        self.require_project(project).await?;
        self.require_project_secret(project, secret).await?;
        let caller = crate::services::lookup::not_found(
            "agent",
            agent.to_string(),
            self.deps.agents.get(agent).await?,
        )?;
        if caller.project_id() != project {
            return Err(AppError::NotFound {
                entity: "agent",
                id: agent.to_string(),
            });
        }
        crate::services::lock(&self.once_grants).insert((agent, secret));
        self.publish(project);
        Ok(())
    }

    /// Whether a one-shot grant is waiting for `(agent, secret)`.
    pub(super) fn has_once_grant(&self, agent: AgentId, secret: SecretId) -> bool {
        crate::services::lock(&self.once_grants).contains(&(agent, secret))
    }

    /// Consumes one-shot grants after a successful resolve.
    pub(super) fn consume_once_grants(&self, agent: AgentId, matched: &[Secret]) {
        let mut grants = crate::services::lock(&self.once_grants);
        for secret in matched {
            grants.remove(&(agent, secret.id()));
        }
    }

    async fn confirm_presence(&self, reason: &str) -> AppResult<()> {
        match self.presence.confirm(reason).await? {
            UserPresenceOutcome::Allowed => Ok(()),
            UserPresenceOutcome::Refused => Err(AppError::Validation(
                "authentication was cancelled or failed".into(),
            )),
            UserPresenceOutcome::Unavailable => Err(AppError::Validation(
                "this machine has no way to confirm the user is present".into(),
            )),
        }
    }
}
