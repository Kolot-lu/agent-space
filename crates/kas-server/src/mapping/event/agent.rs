//! Domain agent timeline events → wire DTOs.

use kas_domain::{self as domain};
use kas_protocol::{
    self as wire, AgentEvent, AgentEventKind, PlanEntry, PlanEntryStatus, StopReason,
    ToolCallStatus, ToolKind,
};

use crate::mapping::agent::token_usage;
use crate::mapping::time::unix_millis;

/// Maps a domain agent timeline event to the wire DTO.
#[must_use]
pub(crate) fn agent_event(event: &domain::AgentEvent) -> AgentEvent {
    AgentEvent {
        agent_id: wire::AgentId::new(event.agent_id.to_string()),
        seq: event.seq,
        at: unix_millis(event.at),
        kind: agent_event_kind(&event.kind),
    }
}

fn agent_event_kind(kind: &domain::AgentEventKind) -> AgentEventKind {
    match kind {
        domain::AgentEventKind::Started => AgentEventKind::Started,
        domain::AgentEventKind::UserMessage { text, attachments } => {
            user_message(text, attachments)
        }
        domain::AgentEventKind::AssistantText { text } => {
            AgentEventKind::AssistantText { text: text.clone() }
        }
        domain::AgentEventKind::Thought { text } => AgentEventKind::Thought { text: text.clone() },
        domain::AgentEventKind::ToolCall {
            call_id,
            title,
            tool_kind,
            description,
            added,
            removed,
        } => AgentEventKind::ToolCall {
            call_id: call_id.clone(),
            title: title.clone(),
            tool_kind: tool_kind_wire(*tool_kind),
            description: description.clone(),
            added: *added,
            removed: *removed,
        },
        domain::AgentEventKind::ToolResult {
            call_id,
            status,
            output,
        } => tool_result(call_id, *status, output.as_deref()),
        domain::AgentEventKind::Plan { entries } => plan_kind(entries),
        domain::AgentEventKind::PermissionRequested { request_id } => {
            AgentEventKind::PermissionRequested {
                request_id: wire::PermissionRequestId::new(request_id.to_string()),
            }
        }
        domain::AgentEventKind::Usage { usage } => AgentEventKind::Usage {
            usage: token_usage(*usage),
        },
        domain::AgentEventKind::ContextUsage {
            used_tokens,
            window_tokens,
        } => AgentEventKind::ContextUsage {
            used_tokens: *used_tokens,
            window_tokens: *window_tokens,
        },
        domain::AgentEventKind::TurnFinished { stop_reason } => turn_finished(*stop_reason),
        domain::AgentEventKind::Error { message } => AgentEventKind::Error {
            message: message.clone(),
        },
        domain::AgentEventKind::LimitHit {
            kind,
            resets_at,
            message,
        } => limit_hit(*kind, *resets_at, message),
        domain::AgentEventKind::Exited { exit_code } => AgentEventKind::Exited {
            exit_code: *exit_code,
        },
        domain::AgentEventKind::Compacted => AgentEventKind::Compacted,
        domain::AgentEventKind::SessionClosed { reason } => AgentEventKind::SessionClosed {
            reason: sleep_reason(*reason),
        },
        domain::AgentEventKind::SessionResumed { fresh } => {
            AgentEventKind::SessionResumed { fresh: *fresh }
        }
    }
}

fn sleep_reason(reason: domain::SleepReason) -> wire::SleepReason {
    match reason {
        domain::SleepReason::TaskDone => wire::SleepReason::TaskDone,
        domain::SleepReason::IdleTimeout { minutes } => wire::SleepReason::IdleTimeout { minutes },
        domain::SleepReason::LowMemory { used_percent } => {
            wire::SleepReason::LowMemory { used_percent }
        }
        domain::SleepReason::SlotNeeded => wire::SleepReason::SlotNeeded,
        domain::SleepReason::Manual => wire::SleepReason::Manual,
        domain::SleepReason::DaemonRestart => wire::SleepReason::DaemonRestart,
    }
}

fn user_message(text: &str, attachments: &[domain::AttachmentId]) -> AgentEventKind {
    AgentEventKind::UserMessage {
        text: text.to_owned(),
        attachments: attachments
            .iter()
            .copied()
            .map(crate::mapping::ids::attachment_id_out)
            .collect(),
    }
}

fn tool_result(
    call_id: &str,
    status: domain::ToolCallStatus,
    output: Option<&str>,
) -> AgentEventKind {
    AgentEventKind::ToolResult {
        call_id: call_id.to_owned(),
        status: tool_call_status(status),
        output: output.map(clip_output),
    }
}

/// Longest tool output the app gets. The event log keeps the whole text.
const MAX_OUTPUT_BYTES: usize = 256 * 1024;

fn clip_output(output: &str) -> String {
    if output.len() <= MAX_OUTPUT_BYTES {
        return output.to_owned();
    }
    let shown = &output[..output.floor_char_boundary(MAX_OUTPUT_BYTES)];
    format!(
        "{shown}\n[shortened: {} KiB of {} KiB shown]",
        shown.len() >> 10,
        output.len() >> 10
    )
}

fn plan_kind(entries: &[domain::PlanEntry]) -> AgentEventKind {
    AgentEventKind::Plan {
        entries: entries
            .iter()
            .map(|entry| PlanEntry {
                content: entry.content.clone(),
                status: match entry.status {
                    domain::PlanEntryStatus::Pending => PlanEntryStatus::Pending,
                    domain::PlanEntryStatus::InProgress => PlanEntryStatus::InProgress,
                    domain::PlanEntryStatus::Completed => PlanEntryStatus::Completed,
                },
            })
            .collect(),
    }
}

fn turn_finished(stop_reason: domain::StopReason) -> AgentEventKind {
    AgentEventKind::TurnFinished {
        stop_reason: match stop_reason {
            domain::StopReason::EndTurn => StopReason::EndTurn,
            domain::StopReason::MaxTokens => StopReason::MaxTokens,
            domain::StopReason::MaxTurnRequests => StopReason::MaxTurnRequests,
            domain::StopReason::Refusal => StopReason::Refusal,
            domain::StopReason::Cancelled => StopReason::Cancelled,
        },
    }
}

fn limit_hit(
    kind: domain::LimitKind,
    resets_at: Option<time::OffsetDateTime>,
    message: &str,
) -> AgentEventKind {
    AgentEventKind::LimitHit {
        kind: kind.name().to_owned(),
        resets_at: resets_at.map(unix_millis),
        message: message.to_owned(),
    }
}

fn tool_kind_wire(kind: domain::ToolKind) -> ToolKind {
    match kind {
        domain::ToolKind::Read => ToolKind::Read,
        domain::ToolKind::Edit => ToolKind::Edit,
        domain::ToolKind::Delete => ToolKind::Delete,
        domain::ToolKind::Move => ToolKind::Move,
        domain::ToolKind::Search => ToolKind::Search,
        domain::ToolKind::Execute => ToolKind::Execute,
        domain::ToolKind::Think => ToolKind::Think,
        domain::ToolKind::Fetch => ToolKind::Fetch,
        domain::ToolKind::Other => ToolKind::Other,
    }
}

fn tool_call_status(status: domain::ToolCallStatus) -> ToolCallStatus {
    match status {
        domain::ToolCallStatus::Pending => ToolCallStatus::Pending,
        domain::ToolCallStatus::InProgress => ToolCallStatus::InProgress,
        domain::ToolCallStatus::Completed => ToolCallStatus::Completed,
        domain::ToolCallStatus::Failed => ToolCallStatus::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_OUTPUT_BYTES, clip_output};

    #[test]
    fn long_output_is_shortened_on_a_character_boundary() {
        assert_eq!(clip_output("short"), "short");
        let long = "я".repeat(MAX_OUTPUT_BYTES);
        let clipped = clip_output(&format!("a{long}"));
        assert!(clipped.len() < MAX_OUTPUT_BYTES + 100);
        assert!(
            clipped.ends_with("[shortened: 255 KiB of 512 KiB shown]"),
            "{}",
            &clipped[clipped.len() - 60..]
        );
    }
}
