//! One recorded injection of a secret. Values are never stored on this type.

use crate::{AgentId, DomainError, ProjectId, SecretId, SecretUseId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

const COMMAND_MAX_CHARS: usize = 300;

/// One injection of a secret.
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

    /// Secret that was injected.
    #[must_use]
    pub const fn secret(&self) -> SecretId {
        self.secret
    }

    /// Project of the injection.
    #[must_use]
    pub const fn project(&self) -> ProjectId {
        self.project
    }

    /// Agent that requested the injection, if any.
    #[must_use]
    pub const fn agent(&self) -> Option<AgentId> {
        self.agent
    }

    /// Truncated command line shown in the audit row.
    #[must_use]
    pub fn command(&self) -> Option<&str> {
        self.command.as_deref()
    }

    /// When the injection was recorded.
    #[must_use]
    pub const fn at(&self) -> OffsetDateTime {
        self.at
    }
}
