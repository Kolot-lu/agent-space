//! Permission requests raised by agents for tool use.

use crate::{AgentId, DomainError, PermissionRequestId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Kind of permission decision offered to the answerer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionOptionKind {
    /// Allow this call once.
    AllowOnce,
    /// Allow matching calls going forward.
    AllowAlways,
    /// Reject this call once.
    RejectOnce,
    /// Reject matching calls going forward.
    RejectAlways,
}

/// One selectable option on a permission request.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PermissionOption {
    /// Stable option id within the request.
    pub id: String,
    /// Human-readable label.
    pub label: String,
    /// Semantic kind of the option.
    pub kind: PermissionOptionKind,
}

/// Who answered a permission request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answerer {
    /// Automatic policy.
    Policy,
    /// Coordinator agent.
    Coordinator,
    /// Human user.
    User,
}

/// Resolution state of a permission request.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PermissionStatus {
    /// Awaiting an answer.
    Pending,
    /// Answered with an option id.
    Answered {
        /// Chosen option id.
        option_id: String,
        /// Who answered.
        by: Answerer,
    },
    /// Cancelled without an answer.
    Cancelled,
}

/// A permission prompt for a tool call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionRequest {
    id: PermissionRequestId,
    agent_id: AgentId,
    tool_title: String,
    description: String,
    options: Vec<PermissionOption>,
    status: PermissionStatus,
    created_at: OffsetDateTime,
}

impl PermissionRequest {
    /// Creates a pending request; options must be non-empty with unique ids.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when options are empty or contain duplicate ids.
    pub fn new(
        id: PermissionRequestId,
        agent_id: AgentId,
        tool_title: String,
        description: String,
        options: Vec<PermissionOption>,
        created_at: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        if options.is_empty() {
            return Err(DomainError::Invalid {
                field: "options",
                reason: "must not be empty",
            });
        }
        let mut seen = Vec::with_capacity(options.len());
        for option in &options {
            if seen.contains(&option.id) {
                return Err(DomainError::Invalid {
                    field: "options",
                    reason: "option ids must be unique",
                });
            }
            seen.push(option.id.clone());
        }
        Ok(Self {
            id,
            agent_id,
            tool_title,
            description,
            options,
            status: PermissionStatus::Pending,
            created_at,
        })
    }

    /// Request identifier.
    #[must_use]
    pub fn id(&self) -> PermissionRequestId {
        self.id
    }

    /// Agent that raised the request.
    #[must_use]
    pub fn agent_id(&self) -> AgentId {
        self.agent_id
    }

    /// Short tool title.
    #[must_use]
    pub fn tool_title(&self) -> &str {
        &self.tool_title
    }

    /// Longer description of the action.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Offered options.
    #[must_use]
    pub fn options(&self) -> &[PermissionOption] {
        &self.options
    }

    /// Current status.
    #[must_use]
    pub fn status(&self) -> &PermissionStatus {
        &self.status
    }

    /// Creation time.
    #[must_use]
    pub fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    /// Answers with an offered option id.
    ///
    /// # Errors
    /// Returns [`DomainError::PermissionAlreadyResolved`] or [`DomainError::UnknownPermissionOption`].
    pub fn answer(
        &mut self,
        option_id: &str,
        by: Answerer,
    ) -> Result<&PermissionOption, DomainError> {
        if !matches!(self.status, PermissionStatus::Pending) {
            return Err(DomainError::PermissionAlreadyResolved);
        }
        let index = self
            .options
            .iter()
            .position(|option| option.id == option_id)
            .ok_or_else(|| DomainError::UnknownPermissionOption {
                option_id: option_id.to_owned(),
            })?;
        self.status = PermissionStatus::Answered {
            option_id: option_id.to_owned(),
            by,
        };
        Ok(&self.options[index])
    }

    /// Cancels a pending request.
    ///
    /// # Errors
    /// Returns [`DomainError::PermissionAlreadyResolved`] when not pending.
    pub fn cancel(&mut self) -> Result<(), DomainError> {
        if !matches!(self.status, PermissionStatus::Pending) {
            return Err(DomainError::PermissionAlreadyResolved);
        }
        self.status = PermissionStatus::Cancelled;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::OffsetDateTime;
    use uuid::Uuid;

    fn options() -> Vec<PermissionOption> {
        vec![
            PermissionOption {
                id: "allow".into(),
                label: "Allow".into(),
                kind: PermissionOptionKind::AllowOnce,
            },
            PermissionOption {
                id: "reject".into(),
                label: "Reject".into(),
                kind: PermissionOptionKind::RejectOnce,
            },
        ]
    }

    fn sample_request() -> PermissionRequest {
        PermissionRequest::new(
            PermissionRequestId::from_uuid(Uuid::nil()),
            AgentId::from_uuid(Uuid::nil()),
            "Edit".into(),
            "Write file".into(),
            options(),
            OffsetDateTime::UNIX_EPOCH,
        )
        .unwrap()
    }

    #[test]
    fn answer_ok_returns_option() {
        let mut request = sample_request();
        let option = request.answer("allow", Answerer::User).unwrap();
        assert_eq!(option.id, "allow");
        assert!(matches!(
            request.status(),
            PermissionStatus::Answered { option_id, by: Answerer::User }
                if option_id == "allow"
        ));
    }

    #[test]
    fn answer_twice_is_already_resolved() {
        let mut request = sample_request();
        request.answer("allow", Answerer::User).unwrap();
        let err = request.answer("reject", Answerer::User).unwrap_err();
        assert_eq!(err, DomainError::PermissionAlreadyResolved);
    }

    #[test]
    fn unknown_option_id() {
        let mut request = sample_request();
        let err = request.answer("missing", Answerer::Policy).unwrap_err();
        assert_eq!(
            err,
            DomainError::UnknownPermissionOption {
                option_id: "missing".into(),
            }
        );
    }

    #[test]
    fn cancel_after_answer_rejected() {
        let mut request = sample_request();
        request.answer("allow", Answerer::Coordinator).unwrap();
        let err = request.cancel().unwrap_err();
        assert_eq!(err, DomainError::PermissionAlreadyResolved);
    }

    #[test]
    fn duplicate_option_ids_rejected() {
        let err = PermissionRequest::new(
            PermissionRequestId::from_uuid(Uuid::nil()),
            AgentId::from_uuid(Uuid::nil()),
            "Edit".into(),
            "Write".into(),
            vec![
                PermissionOption {
                    id: "same".into(),
                    label: "A".into(),
                    kind: PermissionOptionKind::AllowOnce,
                },
                PermissionOption {
                    id: "same".into(),
                    label: "B".into(),
                    kind: PermissionOptionKind::RejectOnce,
                },
            ],
            OffsetDateTime::UNIX_EPOCH,
        )
        .unwrap_err();
        assert_eq!(
            err,
            DomainError::Invalid {
                field: "options",
                reason: "option ids must be unique",
            }
        );
    }
}
