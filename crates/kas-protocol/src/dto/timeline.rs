//! Agent timeline / event DTOs on the wire.

use crate::dto::agent::TokenUsage;
use crate::ids::{AgentId, AttachmentId, PermissionRequestId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Classification of a tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct PlanEntry {
    /// Plan step text.
    pub content: String,
    /// Step status.
    pub status: PlanEntryStatus,
}

/// Payload variants for an agent timeline event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentEventKind {
    /// Session/agent started.
    Started,
    /// A message the human user sent to this agent (Feed or agent chat). Recorded when sent, before
    /// the agent reads it, so it shows even while the agent is busy.
    UserMessage {
        /// Message text as typed.
        text: String,
        /// Attachment ids sent with the message. Omitted JSON is treated as empty.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<AttachmentId>>")]
        #[ts(optional)]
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
        /// What a command is for, when the provider sends it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        description: Option<String>,
        /// Lines added by an edit, when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        added: Option<u32>,
        /// Lines removed by an edit, when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        removed: Option<u32>,
    },
    /// A tool call finished or failed.
    ToolResult {
        /// Provider call id.
        call_id: String,
        /// Outcome status.
        status: ToolCallStatus,
        /// Optional textual output.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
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
    /// Context window occupancy snapshot (not billed usage).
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
        /// Snake-case limit kind (`window_5h`, `weekly`, `rate_limit`, `unknown`).
        kind: String,
        /// When the limit is expected to reset, if known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        resets_at: Option<UnixMillis>,
        /// Original provider error text.
        message: String,
    },
    /// Process exited.
    Exited {
        /// Exit code if known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        exit_code: Option<i32>,
    },
    /// The agent's context was compacted.
    Compacted,
    /// The daemon closed the agent's session; it sleeps until the next message.
    SessionClosed {
        /// Why the session was closed.
        reason: SleepReason,
    },
    /// The session was started again; `fresh`: a new session replaced the closed one.
    SessionResumed {
        /// Whether a new provider session replaced the old one.
        fresh: bool,
    },
}

/// Why an agent's session was closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SleepReason {
    /// Its task was approved.
    TaskDone,
    /// Idle longer than the idle timeout.
    IdleTimeout {
        /// Timeout in minutes.
        minutes: u32,
    },
    /// Free memory was low.
    LowMemory {
        /// RAM used percent.
        used_percent: u8,
    },
    /// Evicted so a queued agent could start.
    SlotNeeded,
    /// Closed on request.
    Manual,
    /// Idle when the daemon started.
    DaemonRestart,
}

/// Ordered event in an agent's timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AgentEvent {
    /// Agent that produced the event.
    pub agent_id: AgentId,
    /// Monotonic sequence number per agent.
    pub seq: u64,
    /// Event time as Unix milliseconds.
    pub at: UnixMillis,
    /// Event payload.
    pub kind: AgentEventKind,
}
