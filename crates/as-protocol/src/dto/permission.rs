//! Permission-request DTOs on the wire.

use crate::ids::{AgentId, PermissionRequestId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Kind of permission decision offered to the answerer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct PermissionOption {
    /// Stable option id within the request.
    pub id: String,
    /// Human-readable label.
    pub label: String,
    /// Semantic kind of the option.
    pub kind: PermissionOptionKind,
}

/// Who answered a permission request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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

/// Permission prompt for a tool call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PermissionRequest {
    /// Request id.
    pub id: PermissionRequestId,
    /// Agent that raised the request.
    pub agent_id: AgentId,
    /// Short tool title.
    pub tool_title: String,
    /// Longer description of the action.
    pub description: String,
    /// Offered options.
    pub options: Vec<PermissionOption>,
    /// Current status.
    pub status: PermissionStatus,
    /// Creation time as Unix milliseconds.
    pub created_at: UnixMillis,
}
