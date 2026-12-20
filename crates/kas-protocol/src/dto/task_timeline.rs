//! Task timeline DTOs assembled from stored task data.

use crate::ids::{AgentId, CommandId, MessageId, TaskId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Lane a timeline entry is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TimelineLane {
    /// Agent turns: user/coordinator prompts and assistant replies.
    Turn,
    /// Tool calls of the assignee.
    ToolCall,
    /// Commands run through the daemon (`CommandRun`).
    Command,
    /// Mailbox messages to or from the assignee about this task.
    Message,
    /// Checkpoints of the task.
    Checkpoint,
    /// Review outcomes: completed (to Review), approved, sent back.
    Review,
}

/// What a timeline entry points to, so the UI can open it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TimelineRef {
    /// An agent event: open the agent stream at this seq.
    AgentEvent {
        /// Agent that produced the event.
        agent: AgentId,
        /// Event sequence number in that agent's log.
        seq: u64,
    },
    /// A command run.
    Command {
        /// Command run id.
        command: CommandId,
    },
    /// A mailbox message.
    Message {
        /// Message id.
        message: MessageId,
    },
    /// A checkpoint: the UI can open its diff with the existing checkpoint diff command.
    Checkpoint {
        /// 1-based checkpoint number for the task.
        checkpoint: u32,
    },
    /// A task status change (review lane); no further detail to open.
    Status,
}

/// One entry on the timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimelineEntry {
    /// When it happened.
    pub at: UnixMillis,
    /// End time for entries with a duration (turns, tool calls, commands); `None` for points.
    pub until: Option<UnixMillis>,
    /// Lane this entry is drawn in.
    pub lane: TimelineLane,
    /// Short one-line label (≤ 120 chars, trimmed with an ellipsis).
    pub title: String,
    /// Target the UI can open.
    pub target: TimelineRef,
}

/// Timeline of one task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TaskTimeline {
    /// Task this timeline belongs to.
    pub task: TaskId,
    /// First entry time, or the task's start; `None` when the task never started.
    pub from: Option<UnixMillis>,
    /// Last entry time (or now for a running task); `None` when empty.
    pub to: Option<UnixMillis>,
    /// Ascending by `at`, ties keep source order. At most 5000 entries; `truncated` says if cut.
    pub entries: Vec<TimelineEntry>,
    /// Whether entries were cut to the 5000 cap.
    pub truncated: bool,
}
