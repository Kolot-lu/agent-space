//! Domain events emitted by an agent session.

use crate::{AgentId, PermissionRequestId, TokenUsage};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Classification of a tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    /// Read a file or resource.
    Read,
    /// Edit or write content.
    Edit,
    /// Delete a file or resource.
    Delete,
    /// Move or rename.
    Move,
    /// Search the codebase or web.
    Search,
    /// Execute a command.
    Execute,
    /// Internal reasoning / think tool.
    Think,
    /// Network fetch.
    Fetch,
    /// Unclassified tool.
    Other,
}

/// Progress of a tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolCallStatus {
    /// Queued / not started.
    Pending,
    /// Currently running.
    InProgress,
    /// Finished successfully.
    Completed,
    /// Finished with failure.
    Failed,
}

/// Why a turn stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// Model ended the turn normally.
    EndTurn,
    /// Hit a token limit.
    MaxTokens,
    /// Hit a max turn-request limit.
    MaxTurnRequests,
    /// Model refused.
    Refusal,
    /// Turn was cancelled.
    Cancelled,
}

/// Status of one plan entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanEntryStatus {
    /// Not started.
    Pending,
    /// In progress.
    InProgress,
    /// Completed.
    Completed,
}

/// One entry in an agent plan update.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlanEntry {
    /// Plan step text.
    pub content: String,
    /// Step status.
    pub status: PlanEntryStatus,
}

/// Payload variants for [`AgentEvent`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentEventKind {
    /// Session/agent started.
    Started,
    /// A message the human user sent to this agent (Feed or agent chat). Recorded when sent, before
    /// the agent reads it, so it shows even while the agent is busy.
    UserMessage {
        /// Message text as typed.
        text: String,
    },
    /// Assistant-visible text chunk.
    AssistantText {
        /// Text content.
        text: String,
    },
    /// Internal thought / chain-of-thought chunk.
    Thought {
        /// Thought text.
        text: String,
    },
    /// A tool call began.
    ToolCall {
        /// Provider call id.
        call_id: String,
        /// Display title.
        title: String,
        /// Tool classification.
        tool_kind: ToolKind,
    },
    /// A tool call finished or failed.
    ToolResult {
        /// Provider call id.
        call_id: String,
        /// Outcome status.
        status: ToolCallStatus,
        /// Optional textual output.
        output: Option<String>,
    },
    /// Plan snapshot.
    Plan {
        /// Plan entries.
        entries: Vec<PlanEntry>,
    },
    /// Permission was requested.
    PermissionRequested {
        /// Permission request id.
        request_id: PermissionRequestId,
    },
    /// Token usage update.
    Usage {
        /// Usage delta or snapshot.
        usage: TokenUsage,
    },
    /// Turn finished.
    TurnFinished {
        /// Stop reason.
        stop_reason: StopReason,
    },
    /// Non-fatal or fatal error message.
    Error {
        /// Error text.
        message: String,
    },
    /// Process exited.
    Exited {
        /// Exit code if known.
        exit_code: Option<i32>,
    },
}

/// Ordered event in an agent's timeline.
///
/// `seq` is assigned by the store and is monotonic per agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentEvent {
    /// Agent that produced the event.
    pub agent_id: AgentId,
    /// Monotonic sequence number per agent.
    pub seq: u64,
    /// Event timestamp.
    pub at: OffsetDateTime,
    /// Event payload.
    pub kind: AgentEventKind,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_call_serde_json_shape() {
        let kind = AgentEventKind::ToolCall {
            call_id: "c1".into(),
            title: "Read file".into(),
            tool_kind: ToolKind::Read,
        };
        let json = serde_json::to_value(&kind).unwrap();
        let expected = serde_json::json!({
            "type": "tool_call",
            "call_id": "c1",
            "title": "Read file",
            "tool_kind": "read"
        });
        assert_eq!(json, expected);
    }
}
