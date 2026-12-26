//! Domain events emitted by an agent session.

use crate::{AgentId, AttachmentId, PermissionRequestId, SleepReason, TokenUsage};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Kind of provider usage / rate limit that blocked a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimitKind {
    /// Claude-style rolling 5-hour usage window.
    #[serde(rename = "window_5h")]
    Window5h,
    /// Weekly usage quota.
    Weekly,
    /// Short-term rate limit (HTTP 429, overloaded, …).
    RateLimit,
    /// Provider usage limit without a more specific kind.
    Unknown,
}

impl LimitKind {
    /// Snake-case wire / log name for this kind.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Window5h => "window_5h",
            Self::Weekly => "weekly",
            Self::RateLimit => "rate_limit",
            Self::Unknown => "unknown",
        }
    }
}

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
        /// Attachments sent with the message; omitted from JSON when empty.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        attachments: Vec<AttachmentId>,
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
        /// What a command is for, when the provider sends it (redacted like `title`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
        /// Lines added by an edit, when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        added: Option<u32>,
        /// Lines removed by an edit, when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        removed: Option<u32>,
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
    /// Context window occupancy snapshot; never counted as billed usage.
    ContextUsage {
        /// Tokens currently held in the context window.
        used_tokens: u64,
        /// Size of the context window, in tokens.
        window_tokens: u64,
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
    /// Provider usage or rate limit that should wait instead of failing.
    LimitHit {
        /// Classified limit kind.
        kind: LimitKind,
        /// When the limit is expected to reset, if the provider said so.
        resets_at: Option<OffsetDateTime>,
        /// Original provider error text.
        message: String,
    },
    /// Process exited.
    Exited {
        /// Exit code if known.
        exit_code: Option<i32>,
    },
    /// The provider finished compacting the agent's context (live signal only).
    Compacted,
    /// The daemon closed the agent's session; the agent sleeps until the next prompt.
    SessionClosed {
        /// Why the session was closed.
        reason: SleepReason,
    },
    /// The session was started again. `fresh`: the provider could not reload it, so a new
    /// session got the context state block instead of the old history.
    SessionResumed {
        /// Whether a new provider session replaced the old one.
        fresh: bool,
    },
}

impl AgentEventKind {
    /// Maps every text field through `f`. Non-text fields are unchanged.
    ///
    /// The match is exhaustive so a new variant must decide whether it carries text.
    #[must_use]
    pub fn map_text(self, f: impl FnMut(String) -> String) -> Self {
        crate::event_map::map_kind_text(self, f)
    }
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
            description: None,
            added: None,
            removed: None,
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

    #[test]
    fn limit_hit_serde_json_shape() {
        let kind = AgentEventKind::LimitHit {
            kind: LimitKind::Window5h,
            resets_at: Some(OffsetDateTime::UNIX_EPOCH),
            message: "5-hour limit reached".into(),
        };
        let json = serde_json::to_value(&kind).unwrap();
        assert_eq!(json["type"], "limit_hit");
        assert_eq!(json["kind"], "window_5h");
        assert_eq!(json["message"], "5-hour limit reached");
        assert_eq!(LimitKind::Weekly.name(), "weekly");
        assert_eq!(LimitKind::RateLimit.name(), "rate_limit");
        assert_eq!(LimitKind::Unknown.name(), "unknown");
    }

    #[test]
    fn map_text_masks_text_fields_and_keeps_ids() {
        let kind = AgentEventKind::ToolResult {
            call_id: "c1".into(),
            status: ToolCallStatus::Completed,
            output: Some("token fake-map".into()),
        };
        let mapped = kind.map_text(|text| text.replace("fake-map", "‹secret:TOKEN›"));
        assert_eq!(
            mapped,
            AgentEventKind::ToolResult {
                call_id: "c1".into(),
                status: ToolCallStatus::Completed,
                output: Some("token ‹secret:TOKEN›".into()),
            }
        );
        let started = AgentEventKind::Started.map_text(|_| "nope".into());
        assert_eq!(started, AgentEventKind::Started);
    }

    #[test]
    fn user_message_without_attachments_decodes() {
        let json = r#"{"type":"user_message","text":"hello"}"#;
        let kind: AgentEventKind = serde_json::from_str(json).unwrap();
        assert_eq!(
            kind,
            AgentEventKind::UserMessage {
                text: "hello".into(),
                attachments: Vec::new(),
            }
        );
    }
}
