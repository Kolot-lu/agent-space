//! Validated string newtypes used across the domain model.

use crate::DomainError;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

macro_rules! define_name {
    ($(#[$meta:meta])* $name:ident, field = $field:literal, validate = $validate:path) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Validates and wraps the string.
            ///
            /// # Errors
            /// Returns [`DomainError::Invalid`] when the value fails the type's rule.
            pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
                let value = value.into();
                $validate($field, &value)?;
                Ok(Self(value))
            }

            /// Returns the inner string slice.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl Display for $name {
            fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl TryFrom<String> for $name {
            type Error = DomainError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}

fn has_control_char(value: &str) -> bool {
    value.chars().any(char::is_control)
}

fn validate_trimmed_title(
    field: &'static str,
    value: &str,
    max_chars: usize,
) -> Result<(), DomainError> {
    if value != value.trim() {
        return Err(DomainError::Invalid {
            field,
            reason: "must not have leading or trailing whitespace",
        });
    }
    let len = value.chars().count();
    if len == 0 {
        return Err(DomainError::Invalid {
            field,
            reason: "must not be empty",
        });
    }
    if len > max_chars {
        return Err(DomainError::Invalid {
            field,
            reason: "too long",
        });
    }
    if has_control_char(value) {
        return Err(DomainError::Invalid {
            field,
            reason: "must not contain control characters",
        });
    }
    Ok(())
}

fn validate_project_name(field: &'static str, value: &str) -> Result<(), DomainError> {
    validate_trimmed_title(field, value, 80)
}

fn validate_task_title(field: &'static str, value: &str) -> Result<(), DomainError> {
    validate_trimmed_title(field, value, 200)
}

fn validate_slug(field: &'static str, value: &str) -> Result<(), DomainError> {
    let valid = value.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && value.len() <= 32
        && value
            .bytes()
            .skip(1)
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if valid && value.is_ascii() && !value.is_empty() {
        return Ok(());
    }
    Err(DomainError::Invalid {
        field,
        reason: "must match slug ^[a-z][a-z0-9-]{0,31}$",
    })
}

fn validate_token(field: &'static str, value: &str, max_chars: usize) -> Result<(), DomainError> {
    if value.is_empty() {
        return Err(DomainError::Invalid {
            field,
            reason: "must not be empty",
        });
    }
    if value.chars().count() > max_chars {
        return Err(DomainError::Invalid {
            field,
            reason: "too long",
        });
    }
    if value.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(DomainError::Invalid {
            field,
            reason: "must not contain whitespace or control characters",
        });
    }
    Ok(())
}

fn validate_model_token(field: &'static str, value: &str) -> Result<(), DomainError> {
    validate_token(field, value, 128)
}

fn validate_session_id(field: &'static str, value: &str) -> Result<(), DomainError> {
    validate_token(field, value, 256)
}

define_name!(
    /// Display name of a project: trimmed, 1–80 characters, no control characters.
    ProjectName,
    field = "project_name",
    validate = validate_project_name
);
define_name!(
    /// Slug naming an agent within a project: lowercase ASCII letter first, then letters, digits or `-`, at most 32 characters.
    AgentName,
    field = "agent_name",
    validate = validate_slug
);
define_name!(
    /// Slug naming a role: lowercase ASCII letter first, then letters, digits or `-`, at most 32 characters.
    RoleName,
    field = "role_name",
    validate = validate_slug
);
define_name!(
    /// Slug naming a repository within a project: lowercase ASCII letter first, then letters, digits or `-`, at most 32 characters.
    RepoName,
    field = "repo_name",
    validate = validate_slug
);
define_name!(
    /// Slug identifying a provider: lowercase ASCII letter first, then letters, digits or `-`, at most 32 characters.
    ProviderId,
    field = "provider_id",
    validate = validate_slug
);
define_name!(
    /// Model identifier within a provider: non-empty, at most 128 characters, no whitespace or control characters.
    ModelId,
    field = "model_id",
    validate = validate_model_token
);
define_name!(
    /// Reasoning-effort hint for a model: non-empty, at most 128 characters, no whitespace or control characters.
    ReasoningEffort,
    field = "reasoning_effort",
    validate = validate_model_token
);
define_name!(
    /// Title of a task: trimmed, 1–200 characters, no control characters.
    TaskTitle,
    field = "task_title",
    validate = validate_task_title
);
define_name!(
    /// Provider session identifier: non-empty, at most 256 characters, no whitespace or control characters.
    SessionId,
    field = "session_id",
    validate = validate_session_id
);

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_invalid<T>(result: &Result<T, DomainError>) {
        assert!(matches!(result, Err(DomainError::Invalid { .. })));
    }

    #[test]
    fn project_name_valid_and_invalid() {
        assert!(ProjectName::new("My Project").is_ok());
        assert!(ProjectName::new("a").is_ok());
        assert_invalid(&ProjectName::new(""));
        assert_invalid(&ProjectName::new(" leading"));
        assert_invalid(&ProjectName::new("a".repeat(81)));
        assert_invalid(&ProjectName::new("bad\nname"));
    }

    #[test]
    fn agent_name_valid_and_invalid() {
        assert!(AgentName::new("worker").is_ok());
        assert!(AgentName::new("a1-b").is_ok());
        assert_invalid(&AgentName::new(""));
        assert_invalid(&AgentName::new("Bad"));
        assert_invalid(&AgentName::new("a".repeat(33)));
        assert_invalid(&AgentName::new("has space"));
    }

    #[test]
    fn role_name_valid_and_invalid() {
        assert!(RoleName::new("core").is_ok());
        assert!(RoleName::new("ui-lead").is_ok());
        assert_invalid(&RoleName::new(""));
        assert_invalid(&RoleName::new("-bad"));
        assert_invalid(&RoleName::new("Upper"));
    }

    #[test]
    fn provider_id_valid_and_invalid() {
        assert!(ProviderId::new("claude").is_ok());
        assert!(ProviderId::new("cursor-agent").is_ok());
        assert_invalid(&ProviderId::new(""));
        assert_invalid(&ProviderId::new("Claude"));
        assert_invalid(&ProviderId::new("a_b"));
    }

    #[test]
    fn model_id_valid_and_invalid() {
        assert!(ModelId::new("gpt-5").is_ok());
        assert!(ModelId::new("claude-opus-4").is_ok());
        assert_invalid(&ModelId::new(""));
        assert_invalid(&ModelId::new("has space"));
        assert_invalid(&ModelId::new("a".repeat(129)));
        assert_invalid(&ModelId::new("bad\tname"));
    }

    #[test]
    fn reasoning_effort_valid_and_invalid() {
        assert!(ReasoningEffort::new("high").is_ok());
        assert!(ReasoningEffort::new("xhigh").is_ok());
        assert_invalid(&ReasoningEffort::new(""));
        assert_invalid(&ReasoningEffort::new(" too"));
        assert_invalid(&ReasoningEffort::new("a".repeat(129)));
    }

    #[test]
    fn task_title_valid_and_invalid() {
        assert!(TaskTitle::new("Implement domain").is_ok());
        assert!(TaskTitle::new("x").is_ok());
        assert_invalid(&TaskTitle::new(""));
        assert_invalid(&TaskTitle::new(" trailing "));
        assert_invalid(&TaskTitle::new("a".repeat(201)));
        assert_invalid(&TaskTitle::new("bad\0title"));
    }

    #[test]
    fn session_id_valid_and_invalid() {
        assert!(SessionId::new("sess-1").is_ok());
        assert!(SessionId::new("abc").is_ok());
        assert_invalid(&SessionId::new(""));
        assert_invalid(&SessionId::new("has space"));
        assert_invalid(&SessionId::new("a".repeat(257)));
    }

    #[test]
    fn serde_rejects_invalid_agent_name() {
        let result = serde_json::from_str::<AgentName>("\"Bad Name\"");
        assert!(result.is_err());
    }
}
