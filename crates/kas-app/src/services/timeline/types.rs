//! Domain-side task timeline types.

use kas_domain::{AgentId, CommandId, MessageId, TaskId};
use time::OffsetDateTime;

/// Lane a timeline entry is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimelineLane {
    /// Agent turns: user/coordinator prompts and assistant replies.
    Turn,
    /// Tool calls of the assignee.
    ToolCall,
    /// Commands run through the daemon.
    Command,
    /// Mailbox messages to or from the assignee.
    Message,
    /// Checkpoints of the task.
    Checkpoint,
    /// Review outcomes: approved or sent back.
    Review,
}

/// What a timeline entry points to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimelineRef {
    /// An agent event at this sequence number.
    AgentEvent {
        /// Agent that produced the event.
        agent: AgentId,
        /// Event sequence number.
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
    /// A checkpoint number for the task.
    Checkpoint {
        /// 1-based checkpoint number.
        checkpoint: u32,
    },
    /// A task status change with no further detail.
    Status,
}

/// One entry on the timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineEntry {
    /// When it happened.
    pub at: OffsetDateTime,
    /// End time for entries with a duration; `None` for points.
    pub until: Option<OffsetDateTime>,
    /// Lane this entry is drawn in.
    pub lane: TimelineLane,
    /// Short one-line label.
    pub title: String,
    /// Target the UI can open.
    pub target: TimelineRef,
}

/// Timeline of one task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskTimeline {
    /// Task this timeline belongs to.
    pub task: TaskId,
    /// First entry time, or the task's start; `None` when the task never started.
    pub from: Option<OffsetDateTime>,
    /// Last entry time (or now for a running task); `None` when empty.
    pub to: Option<OffsetDateTime>,
    /// Ascending by `at`, ties keep source order.
    pub entries: Vec<TimelineEntry>,
    /// Whether entries were cut to the 5000 cap.
    pub truncated: bool,
}
