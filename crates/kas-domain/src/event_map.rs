//! Text mapping for [`AgentEventKind`].

use crate::event::{AgentEventKind, PlanEntry};

/// Applies `f` to every text field of `kind`.
pub(crate) fn map_kind_text(
    kind: AgentEventKind,
    mut f: impl FnMut(String) -> String,
) -> AgentEventKind {
    match kind {
        AgentEventKind::Started
        | AgentEventKind::PermissionRequested { .. }
        | AgentEventKind::Usage { .. }
        | AgentEventKind::ContextUsage { .. }
        | AgentEventKind::TurnFinished { .. }
        | AgentEventKind::Exited { .. }
        | AgentEventKind::Compacted
        | AgentEventKind::SessionClosed { .. }
        | AgentEventKind::SessionResumed { .. } => kind,
        AgentEventKind::UserMessage { text, attachments } => AgentEventKind::UserMessage {
            text: f(text),
            attachments,
        },
        AgentEventKind::AssistantText { text } => AgentEventKind::AssistantText { text: f(text) },
        AgentEventKind::Thought { text } => AgentEventKind::Thought { text: f(text) },
        AgentEventKind::ToolCall {
            call_id,
            title,
            tool_kind,
            description,
            added,
            removed,
        } => AgentEventKind::ToolCall {
            call_id,
            title: f(title),
            tool_kind,
            description: description.map(&mut f),
            added,
            removed,
        },
        AgentEventKind::ToolResult {
            call_id,
            status,
            output,
        } => AgentEventKind::ToolResult {
            call_id,
            status,
            output: output.map(&mut f),
        },
        AgentEventKind::Plan { entries } => AgentEventKind::Plan {
            entries: entries
                .into_iter()
                .map(|entry| PlanEntry {
                    content: f(entry.content),
                    status: entry.status,
                })
                .collect(),
        },
        AgentEventKind::Error { message } => AgentEventKind::Error {
            message: f(message),
        },
        AgentEventKind::LimitHit {
            kind,
            resets_at,
            message,
        } => AgentEventKind::LimitHit {
            kind,
            resets_at,
            message: f(message),
        },
    }
}
