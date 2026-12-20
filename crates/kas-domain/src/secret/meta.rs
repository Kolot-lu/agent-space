//! Secret metadata. Values live in the vault, never on this type.

use super::SecretKey;
use super::names::{SecretEnv, SecretName};
use crate::{AgentId, DomainError, ProjectId, RepoId, SecretId, SecretUseId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

const DESCRIPTION_MAX_CHARS: usize = 300;
const COMMAND_MAX_CHARS: usize = 300;

/// Where a secret applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SecretScope {
    /// Visible to the whole project.
    Project,
    /// Bound to one repository of the project.
    Repo {
        /// Repository the secret belongs to.
        repo: RepoId,
    },
}

/// Secret metadata. The value is never part of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Secret {
    id: SecretId,
    project: ProjectId,
    name: SecretName,
    description: String,
    scope: SecretScope,
    env: SecretEnv,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

impl Secret {
    /// Builds metadata after validating the description.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the description is too long.
    pub fn new(
        id: SecretId,
        project: ProjectId,
        name: SecretName,
        description: String,
        scope: SecretScope,
        env: SecretEnv,
        at: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        Ok(Self {
            id,
            project,
            name,
            description: normalize_description(description)?,
            scope,
            env,
            created_at: at,
            updated_at: at,
        })
    }

    /// Replaces the description and bumps `updated_at`.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the description is too long.
    pub fn set_description(
        &mut self,
        description: String,
        at: OffsetDateTime,
    ) -> Result<(), DomainError> {
        self.description = normalize_description(description)?;
        self.updated_at = at;
        Ok(())
    }

    /// Marks the value as replaced.
    pub fn touch(&mut self, at: OffsetDateTime) {
        self.updated_at = at;
    }

    /// Vault key for this secret (`secret.<uuid>`).
    #[must_use]
    pub fn key(&self) -> SecretKey {
        SecretKey::for_secret(self.id)
    }

    /// Secret identifier.
    #[must_use]
    pub const fn id(&self) -> SecretId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub const fn project(&self) -> ProjectId {
        self.project
    }

    /// Env-var style name.
    #[must_use]
    pub fn name(&self) -> &SecretName {
        &self.name
    }

    /// Short description shown to agents.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Project or repo scope.
    #[must_use]
    pub const fn scope(&self) -> SecretScope {
        self.scope
    }

    /// Environment label.
    #[must_use]
    pub fn env(&self) -> &SecretEnv {
        &self.env
    }

    /// Creation time.
    #[must_use]
    pub const fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    /// Last metadata or value change.
    #[must_use]
    pub const fn updated_at(&self) -> OffsetDateTime {
        self.updated_at
    }
}

/// One injection of a secret (written by a later phase).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretUse {
    id: SecretUseId,
    secret: SecretId,
    project: ProjectId,
    agent: Option<AgentId>,
    command: Option<String>,
    at: OffsetDateTime,
}

impl SecretUse {
    /// Builds an audit row after validating the optional command line.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `command` is longer than 300 characters.
    pub fn new(
        id: SecretUseId,
        secret: SecretId,
        project: ProjectId,
        agent: Option<AgentId>,
        command: Option<String>,
        at: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        if let Some(line) = command.as_deref()
            && line.chars().count() > COMMAND_MAX_CHARS
        {
            return Err(DomainError::Invalid {
                field: "secret use command",
                reason: "too long",
            });
        }
        Ok(Self {
            id,
            secret,
            project,
            agent,
            command,
            at,
        })
    }

    /// Use identifier.
    #[must_use]
    pub const fn id(&self) -> SecretUseId {
        self.id
    }
}

fn normalize_description(mut description: String) -> Result<String, DomainError> {
    let start = description.len() - description.trim_start().len();
    if start > 0 {
        description.replace_range(..start, "");
    }
    description.truncate(description.trim_end().len());
    if description.chars().count() > DESCRIPTION_MAX_CHARS {
        return Err(DomainError::Invalid {
            field: "secret description",
            reason: "too long",
        });
    }
    Ok(description)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn sample() -> Secret {
        Secret::new(
            SecretId::from_uuid(Uuid::from_u128(1)),
            ProjectId::from_uuid(Uuid::from_u128(2)),
            SecretName::new("DATABASE_URL").expect("name"),
            "  postgres for tests  ".into(),
            SecretScope::Project,
            SecretEnv::default_env(),
            OffsetDateTime::UNIX_EPOCH,
        )
        .expect("secret")
    }

    #[test]
    fn description_is_trimmed_and_capped() {
        let secret = sample();
        assert_eq!(secret.description(), "postgres for tests");
        assert_eq!(secret.key().as_str(), format!("secret.{}", secret.id()));
        assert!(
            Secret::new(
                secret.id(),
                secret.project(),
                secret.name().clone(),
                "x".repeat(301),
                SecretScope::Project,
                SecretEnv::default_env(),
                OffsetDateTime::UNIX_EPOCH,
            )
            .is_err()
        );
    }

    #[test]
    fn empty_description_is_allowed() {
        let mut secret = sample();
        secret
            .set_description("   ".into(), OffsetDateTime::UNIX_EPOCH)
            .expect("empty after trim");
        assert_eq!(secret.description(), "");
    }
}
