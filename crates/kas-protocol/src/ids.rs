//! Wire identifiers and time/request scalars for the UI protocol.

use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use ts_rs::TS;

macro_rules! wire_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
        #[serde(transparent)]
        #[ts(type = "string")]
        pub struct $name(String);

        impl $name {
            /// Wraps a wire id string without validation.
            #[must_use]
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            /// Borrowed wire id string.
            #[must_use]
            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }
        }

        impl Display for $name {
            fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                Display::fmt(&self.0, f)
            }
        }
    };
}

wire_id!(
    /// Opaque project id string on the wire.
    ProjectId
);
wire_id!(
    /// Opaque repository id string on the wire.
    RepoId
);
wire_id!(
    /// Opaque agent id string on the wire.
    AgentId
);
wire_id!(
    /// Opaque task id string on the wire.
    TaskId
);
wire_id!(
    /// Opaque phase id string on the wire.
    PhaseId
);
wire_id!(
    /// Opaque plan-node id string on the wire.
    PlanNodeId
);
wire_id!(
    /// Opaque message id string on the wire.
    MessageId
);
wire_id!(
    /// Opaque permission-request id string on the wire.
    PermissionRequestId
);
wire_id!(
    /// Opaque command-run id string on the wire.
    CommandId
);
wire_id!(
    /// Opaque attachment id string on the wire.
    AttachmentId
);
wire_id!(
    /// Opaque chunked-upload id string on the wire.
    UploadId
);
wire_id!(
    /// Opaque chunked-download id string on the wire.
    DownloadId
);
wire_id!(
    /// Opaque memory-record id string on the wire.
    MemoryRecordId
);
wire_id!(
    /// Opaque report id string on the wire.
    ReportId
);
wire_id!(
    /// Opaque feed-entry id string on the wire.
    FeedEntryId
);
wire_id!(
    /// Opaque secret id string on the wire.
    SecretId
);
wire_id!(
    /// Opaque changeset id string on the wire.
    ChangesetId
);
wire_id!(
    /// Opaque question id string on the wire.
    QuestionId
);
wire_id!(
    /// Opaque id of the questions one agent asked in one call.
    QuestionGroupId
);
wire_id!(
    /// Opaque standing token-budget id string on the wire.
    BudgetId
);
wire_id!(
    /// Opaque task-review id string on the wire.
    ReviewId
);
wire_id!(
    /// Opaque merge-queue entry id string on the wire.
    MergeEntryId
);
wire_id!(
    /// Opaque forge link id string on the wire.
    ForgeLinkId
);
wire_id!(
    /// Opaque queued-prompt id string on the wire.
    QueuedPromptId
);
wire_id!(
    /// Opaque project-move id string on the wire.
    MoveId
);

/// Milliseconds since the Unix epoch, UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "number")]
pub struct UnixMillis(pub i64);

/// Client-chosen request id, unique per websocket connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "number")]
pub struct RequestId(pub u32);
