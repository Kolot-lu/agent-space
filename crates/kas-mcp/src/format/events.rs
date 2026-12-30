//! Agent timeline event formatting.

use crate::format::agent::format_tokens;
use crate::format::summary::truncate;
use kas_domain::{AgentEvent, AgentEventKind, SleepReason, StopReason, ToolCallStatus, ToolKind};

/// Characters of a reply or thought one line carries. Streamed chunks are folded into one event
/// first, so this is a whole answer, not a word.
const REPLY_CHARS: usize = 2000;

/// One-line agent timeline event.
#[must_use]
pub(crate) fn format_agent_event(event: &AgentEvent) -> String {
    format!("seq={} {}", event.seq, format_agent_event_kind(&event.kind))
}

pub(crate) fn format_agent_event_kind(kind: &AgentEventKind) -> String {
    match kind {
        AgentEventKind::Started => "started".into(),
        AgentEventKind::UserMessage { text, attachments } => {
            let line = format!("user {}", truncate(text, 80));
            if attachments.is_empty() {
                line
            } else {
                format!("{line} (+{} attachments)", attachments.len())
            }
        }
        AgentEventKind::AssistantText { text } => {
            format!("assistant {}", truncate(text, REPLY_CHARS))
        }
        AgentEventKind::Thought { text } => format!("thought {}", truncate(text, REPLY_CHARS)),
        AgentEventKind::ToolCall {
            call_id,
            title,
            tool_kind,
            ..
        } => format!(
            "tool_call {call_id} {} {title}",
            format_tool_kind(*tool_kind)
        ),
        AgentEventKind::ToolResult {
            call_id,
            status,
            output,
        } => format!(
            "tool_result {call_id} {} {}",
            format_tool_status(*status),
            output
                .as_deref()
                .map_or_else(|| "-".into(), |text| truncate(text, 60))
        ),
        AgentEventKind::Plan { entries } => format!("plan entries={}", entries.len()),
        AgentEventKind::PermissionRequested { request_id } => {
            format!("permission_requested {request_id}")
        }
        AgentEventKind::Usage { usage } => format!("usage {}", format_tokens(*usage)),
        AgentEventKind::TurnFinished { stop_reason } => {
            format!("turn_finished {}", format_stop_reason(*stop_reason))
        }
        AgentEventKind::Error { message } => format!("error {}", truncate(message, 80)),
        AgentEventKind::LimitHit {
            kind, resets_at, ..
        } => match resets_at {
            Some(at) => match at.format(&time::format_description::well_known::Rfc3339) {
                Ok(instant) => format!("limit hit {} · resets {instant}", kind.name()),
                Err(_) => format!("limit hit {} · reset unknown", kind.name()),
            },
            None => format!("limit hit {} · reset unknown", kind.name()),
        },
        AgentEventKind::Exited { exit_code } => match exit_code {
            Some(code) => format!("exited {code}"),
            None => "exited".into(),
        },
        AgentEventKind::ContextUsage {
            used_tokens,
            window_tokens,
        } => format!("context {used_tokens}/{window_tokens} tokens"),
        AgentEventKind::Compacted => "context compacted".into(),
        AgentEventKind::SessionClosed { reason } => {
            format!("session closed ({})", format_sleep_reason(*reason))
        }
        AgentEventKind::SessionResumed { fresh: false } => "session resumed".into(),
        AgentEventKind::SessionResumed { fresh: true } => "fresh session started".into(),
    }
}

fn format_sleep_reason(reason: SleepReason) -> String {
    match reason {
        SleepReason::TaskDone => "task approved".into(),
        SleepReason::IdleTimeout { minutes } => format!("idle {minutes} min"),
        SleepReason::LowMemory { used_percent } => format!("memory at {used_percent} %"),
        SleepReason::SlotNeeded => "slot needed".into(),
        SleepReason::Manual => "on request".into(),
        SleepReason::DaemonRestart => "after restart".into(),
    }
}

fn format_tool_kind(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::Read => "read",
        ToolKind::Edit => "edit",
        ToolKind::Delete => "delete",
        ToolKind::Move => "move",
        ToolKind::Search => "search",
        ToolKind::Execute => "execute",
        ToolKind::Think => "think",
        ToolKind::Fetch => "fetch",
        ToolKind::Other => "other",
    }
}

pub(crate) fn format_tool_status(status: ToolCallStatus) -> &'static str {
    match status {
        ToolCallStatus::Pending => "pending",
        ToolCallStatus::InProgress => "in_progress",
        ToolCallStatus::Completed => "completed",
        ToolCallStatus::Failed => "failed",
    }
}

fn format_stop_reason(reason: StopReason) -> &'static str {
    match reason {
        StopReason::EndTurn => "end_turn",
        StopReason::MaxTokens => "max_tokens",
        StopReason::MaxTurnRequests => "max_turn_requests",
        StopReason::Refusal => "refusal",
        StopReason::Cancelled => "cancelled",
    }
}
