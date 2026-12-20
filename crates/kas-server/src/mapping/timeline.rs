//! Task timeline DTOs.

use super::time::unix_millis;
use kas_app::{
    TaskTimeline as AppTimeline, TimelineEntry as AppEntry, TimelineLane as AppLane,
    TimelineRef as AppRef,
};
use kas_protocol::{
    AgentId, CommandId, MessageId, TaskId, TaskTimeline, TimelineEntry, TimelineLane, TimelineRef,
};

/// Maps an application task timeline to the wire DTO.
#[must_use]
pub(crate) fn task_timeline(value: &AppTimeline) -> TaskTimeline {
    TaskTimeline {
        task: TaskId::new(value.task.to_string()),
        from: value.from.map(unix_millis),
        to: value.to.map(unix_millis),
        entries: value.entries.iter().map(timeline_entry).collect(),
        truncated: value.truncated,
    }
}

fn timeline_entry(entry: &AppEntry) -> TimelineEntry {
    TimelineEntry {
        at: unix_millis(entry.at),
        until: entry.until.map(unix_millis),
        lane: timeline_lane(entry.lane),
        title: entry.title.clone(),
        target: timeline_ref(&entry.target),
    }
}

fn timeline_lane(lane: AppLane) -> TimelineLane {
    match lane {
        AppLane::Turn => TimelineLane::Turn,
        AppLane::ToolCall => TimelineLane::ToolCall,
        AppLane::Command => TimelineLane::Command,
        AppLane::Message => TimelineLane::Message,
        AppLane::Checkpoint => TimelineLane::Checkpoint,
        AppLane::Review => TimelineLane::Review,
    }
}

fn timeline_ref(target: &AppRef) -> TimelineRef {
    match target {
        AppRef::AgentEvent { agent, seq } => TimelineRef::AgentEvent {
            agent: AgentId::new(agent.to_string()),
            seq: *seq,
        },
        AppRef::Command { command } => TimelineRef::Command {
            command: CommandId::new(command.to_string()),
        },
        AppRef::Message { message } => TimelineRef::Message {
            message: MessageId::new(message.to_string()),
        },
        AppRef::Checkpoint { checkpoint } => TimelineRef::Checkpoint {
            checkpoint: *checkpoint,
        },
        AppRef::Status => TimelineRef::Status,
    }
}
