//! One recorded injection of a secret. Values are never stored on this type.

use crate::{AgentId, DomainError, ProjectId, SecretId, SecretUseId, TaskId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

const COMMAND_MAX_CHARS: usize = 300;

/// Result of one secret-use attempt, shown on the audit log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SecretUseOutcome {
    /// The value was injected into a command.
    #[default]
    Injected,
    /// The role was not granted; the user was asked.
    WaitingForUser,
    /// The user denied the grant.
    Denied,
}

/// One injection of a secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretUse {
    id: SecretUseId,
    secret: SecretId,
    project: ProjectId,
    agent: Option<AgentId>,
    command: Option<String>,
    at: OffsetDateTime,
    /// Task of the requesting agent, when known.
    #[serde(default)]
    task: Option<TaskId>,
    /// Injected, waiting, or denied. Old rows load as injected.
    #[serde(default)]
    outcome: SecretUseOutcome,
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
            task: None,
            outcome: SecretUseOutcome::Injected,
        })
    }

    /// Attaches the task and outcome recorded with this use.
    #[must_use]
    pub fn with_context(mut self, task: Option<TaskId>, outcome: SecretUseOutcome) -> Self {
        self.task = task;
        self.outcome = outcome;
        self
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

    /// Task of the requesting agent, when known.
    #[must_use]
    pub const fn task(&self) -> Option<TaskId> {
        self.task
    }

    /// Injected, waiting for the user, or denied.
    #[must_use]
    pub const fn outcome(&self) -> SecretUseOutcome {
        self.outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn json_without_task_or_outcome_loads_defaults() {
        let used = SecretUse::new(
            SecretUseId::from_uuid(Uuid::from_u128(1)),
            SecretId::from_uuid(Uuid::from_u128(2)),
            ProjectId::from_uuid(Uuid::from_u128(3)),
            None,
            Some("echo".into()),
            OffsetDateTime::UNIX_EPOCH,
        )
        .expect("use");
        let mut value = serde_json::to_value(&used).expect("json");
        let object = value.as_object_mut().expect("object");
        object.remove("task");
        object.remove("outcome");
        let loaded: SecretUse = serde_json::from_value(value).expect("legacy");
        assert_eq!(loaded.task(), None);
        assert_eq!(loaded.outcome(), SecretUseOutcome::Injected);
    }
}
