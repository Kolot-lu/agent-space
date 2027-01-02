//! Typed UUID identifiers for domain entities.

use crate::DomainError;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::str::FromStr;
use uuid::Uuid;

macro_rules! define_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl $name {
            /// Wraps an existing UUID without validation.
            #[must_use]
            pub const fn from_uuid(uuid: Uuid) -> Self {
                Self(uuid)
            }

            /// Returns the inner UUID.
            #[must_use]
            pub const fn as_uuid(&self) -> Uuid {
                self.0
            }
        }

        impl Display for $name {
            fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", self.0.as_hyphenated())
            }
        }

        impl FromStr for $name {
            type Err = DomainError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Uuid::parse_str(s)
                    .map(Self)
                    .map_err(|_| DomainError::Invalid {
                        field: stringify!($name),
                        reason: "not a valid UUID",
                    })
            }
        }
    };
}

define_id!(
    /// Identifies a [`Project`](crate::Project).
    ProjectId
);
define_id!(
    /// Identifies the questions one agent asked in one call.
    QuestionGroupId
);
define_id!(
    /// Identifies an [`Agent`](crate::Agent).
    AgentId
);
define_id!(
    /// Identifies a [`Task`](crate::Task).
    TaskId
);
define_id!(
    /// Identifies a planning phase within a project.
    PhaseId
);
define_id!(
    /// Identifies a [`PlanNode`](crate::PlanNode) in a project plan tree.
    PlanNodeId
);
define_id!(
    /// Identifies a [`Message`](crate::Message).
    MessageId
);
define_id!(
    /// Identifies a [`PermissionRequest`](crate::PermissionRequest).
    PermissionRequestId
);
define_id!(
    /// Identifies a [`Repo`](crate::Repo).
    RepoId
);
define_id!(
    /// Identifier of one command run.
    CommandId
);
define_id!(
    /// Identifies an [`Attachment`](crate::Attachment).
    AttachmentId
);
define_id!(
    /// Identifies one chunked upload in progress.
    UploadId
);
define_id!(
    /// Identifies one chunked download session.
    DownloadId
);
define_id!(
    /// Identifies one move, copy or move back of a project between devices.
    MoveId
);
define_id!(
    /// Identifies a [`MemoryRecord`](crate::MemoryRecord).
    MemoryRecordId
);
define_id!(
    /// Identifies a [`Report`](crate::Report).
    ReportId
);
define_id!(
    /// Identifies a [`FeedEntry`](crate::FeedEntry).
    FeedEntryId
);
define_id!(
    /// Identifies a [`Secret`](crate::Secret).
    SecretId
);
define_id!(
    /// Identifies the vault slot that holds a proposed secret value until the user decides.
    PendingSecretId
);
define_id!(
    /// Identifies a [`SecretUse`](crate::SecretUse).
    SecretUseId
);
define_id!(
    /// Identifies a [`Changeset`](crate::Changeset).
    ChangesetId
);
define_id!(
    /// Identifies a [`Question`](crate::Question).
    QuestionId
);
define_id!(
    /// Identifies an [`McpServerConfig`](crate::McpServerConfig).
    McpServerId
);
define_id!(
    /// Identifies a [`Skill`](crate::Skill).
    SkillId
);
define_id!(
    /// Identifies a [`TokenBudget`](crate::TokenBudget).
    BudgetId
);
define_id!(
    /// Identifies a [`TaskReviewRecord`](crate::TaskReviewRecord).
    ReviewId
);
define_id!(
    /// Identifies a [`MergeEntry`](crate::MergeEntry).
    MergeEntryId
);
define_id!(
    /// Identifies a [`ForgeLink`](crate::ForgeLink).
    ForgeLinkId
);
define_id!(
    /// Identifies a [`QueuedPrompt`](crate::QueuedPrompt).
    QueuedPromptId
);

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn display_parse_round_trip() {
        let uuid = Uuid::parse_str("019a1234-5678-7abc-8def-0123456789ab").unwrap();
        let id = ProjectId::from_uuid(uuid);
        let text = id.to_string();
        assert_eq!(text, "019a1234-5678-7abc-8def-0123456789ab");
        let parsed: ProjectId = text.parse().unwrap();
        assert_eq!(parsed, id);
        assert_eq!(parsed.as_uuid(), uuid);
    }

    #[test]
    fn invalid_string_is_domain_error() {
        let err = "not-a-uuid".parse::<AgentId>().unwrap_err();
        assert_eq!(
            err,
            DomainError::Invalid {
                field: "AgentId",
                reason: "not a valid UUID",
            }
        );
    }

    #[test]
    fn serde_is_bare_string() {
        let uuid = Uuid::parse_str("019a1234-5678-7abc-8def-0123456789ab").unwrap();
        let id = TaskId::from_uuid(uuid);
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, "\"019a1234-5678-7abc-8def-0123456789ab\"");
        let back: TaskId = serde_json::from_str(&json).unwrap();
        assert_eq!(back, id);
    }
}
