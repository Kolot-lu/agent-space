//! Pair assignee events into turn and tool-call timeline entries.

use super::title::{clip_title, first_line_title};
use super::types::{TimelineEntry, TimelineLane, TimelineRef};
use kas_domain::{AgentEvent, AgentEventKind, AgentId, ToolCallStatus};
use std::collections::HashMap;
use time::OffsetDateTime;

const EVENT_PAGE: usize = 500;

/// Inclusive time window for a started task.
#[derive(Clone, Copy)]
pub(super) struct TimeWindow {
    /// Task start.
    pub start: OffsetDateTime,
    /// Task finish, or now while it is still running.
    pub end: OffsetDateTime,
}

impl TimeWindow {
    /// Whether `at` falls inside the window.
    #[must_use]
    pub(super) fn contains(self, at: OffsetDateTime) -> bool {
        at >= self.start && at <= self.end
    }
}

/// Loads every event of `agent`, paging through the log.
pub(super) async fn load_events(
    log: &dyn crate::ports::EventLog,
    agent: AgentId,
) -> crate::AppResult<Vec<AgentEvent>> {
    let mut events = Vec::new();
    let mut after = 0_u64;
    loop {
        let page = log.tail(agent, after, EVENT_PAGE).await?;
        let Some(last) = page.last() else {
            break;
        };
        after = last.seq;
        let done = page.len() < EVENT_PAGE;
        events.extend(page);
        if done {
            break;
        }
    }
    Ok(events)
}

/// Turn and tool-call entries from assignee events inside `window`.
#[must_use]
pub(super) fn entries_from_events(
    agent: AgentId,
    events: &[AgentEvent],
    window: TimeWindow,
) -> Vec<TimelineEntry> {
    let mut entries = Vec::new();
    let mut open_turn: Option<OpenTurn> = None;
    let mut open_tools: HashMap<String, OpenTool> = HashMap::new();
    for event in events {
        match &event.kind {
            AgentEventKind::UserMessage { text, .. } => {
                close_turn(&mut entries, agent, open_turn.take(), None);
                if window.contains(event.at) {
                    open_turn = Some(OpenTurn {
                        seq: event.seq,
                        at: event.at,
                        title: first_line_title(text),
                    });
                }
            }
            AgentEventKind::TurnFinished { .. } => {
                close_turn(&mut entries, agent, open_turn.take(), Some(event.at));
            }
            AgentEventKind::ToolCall { call_id, title, .. } => {
                if window.contains(event.at) {
                    open_tools.insert(
                        call_id.clone(),
                        OpenTool {
                            seq: event.seq,
                            at: event.at,
                            title: clip_title(title),
                        },
                    );
                }
            }
            AgentEventKind::ToolResult {
                call_id, status, ..
            } if is_final(*status) => {
                close_tool(&mut entries, agent, open_tools.remove(call_id), event.at);
            }
            _ => {}
        }
    }
    close_turn(&mut entries, agent, open_turn, None);
    for tool in open_tools.into_values() {
        entries.push(tool_entry(agent, tool, None));
    }
    entries
}

struct OpenTurn {
    seq: u64,
    at: OffsetDateTime,
    title: String,
}

struct OpenTool {
    seq: u64,
    at: OffsetDateTime,
    title: String,
}

fn is_final(status: ToolCallStatus) -> bool {
    matches!(status, ToolCallStatus::Completed | ToolCallStatus::Failed)
}

fn close_turn(
    entries: &mut Vec<TimelineEntry>,
    agent: AgentId,
    turn: Option<OpenTurn>,
    until: Option<OffsetDateTime>,
) {
    let Some(turn) = turn else {
        return;
    };
    entries.push(TimelineEntry {
        at: turn.at,
        until,
        lane: TimelineLane::Turn,
        title: turn.title,
        target: TimelineRef::AgentEvent {
            agent,
            seq: turn.seq,
        },
    });
}

fn close_tool(
    entries: &mut Vec<TimelineEntry>,
    agent: AgentId,
    tool: Option<OpenTool>,
    until: OffsetDateTime,
) {
    let Some(tool) = tool else {
        return;
    };
    entries.push(tool_entry(agent, tool, Some(until)));
}

fn tool_entry(agent: AgentId, tool: OpenTool, until: Option<OffsetDateTime>) -> TimelineEntry {
    TimelineEntry {
        at: tool.at,
        until,
        lane: TimelineLane::ToolCall,
        title: tool.title,
        target: TimelineRef::AgentEvent {
            agent,
            seq: tool.seq,
        },
    }
}
