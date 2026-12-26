//! Maps ACP session updates and permission requests into domain / port types.
//!
//! Unrecognized or non-content session updates are skipped (no [`AgentEventKind::Error`]) so
//! noise like `available_commands_update` does not flood the timeline. Mapping failures that
//! lose required fields emit [`AgentEventKind::Error`] with a short message.

use super::compaction;
pub(crate) use super::map_permission::map_permission_prompt;
use super::map_tool::{diff_output, refresh};
use agent_client_protocol::v1::schema::{
    ContentBlock, PlanEntryStatus as AcpPlanStatus, SessionUpdate, StopReason as AcpStopReason,
    ToolCallStatus as AcpStatus, ToolKind as AcpToolKind, Usage,
};
use kas_domain::{
    AgentEventKind, PlanEntry, PlanEntryStatus, StopReason, TokenUsage, ToolCallStatus, ToolKind,
};

/// Maps one ACP session update into zero or more domain events.
#[must_use]
pub(crate) fn map_session_update(update: SessionUpdate) -> Vec<AgentEventKind> {
    match update {
        SessionUpdate::AgentMessageChunk(chunk) => text_from_block(&chunk.content)
            .map(|text| AgentEventKind::AssistantText { text })
            .into_iter()
            .collect(),
        SessionUpdate::AgentThoughtChunk(chunk) => text_from_block(&chunk.content)
            .map(|text| AgentEventKind::Thought { text })
            .into_iter()
            .collect(),
        SessionUpdate::ToolCall(call) => {
            let compacted = compaction::from_legacy_tool(call.meta.as_ref(), Some(call.status));
            let mut events = vec![AgentEventKind::ToolCall {
                call_id: call.tool_call_id.0.to_string(),
                title: call.title,
                tool_kind: map_tool_kind(call.kind),
                description: None,
                added: None,
                removed: None,
            }];
            events.extend(compacted);
            events
        }
        SessionUpdate::CompactionUpdate(update) => {
            compaction::from_update(&update).into_iter().collect()
        }
        SessionUpdate::ToolCallUpdate(update) => {
            let compacted =
                compaction::from_legacy_tool(update.meta.as_ref(), update.fields.status);
            let status = update.fields.status.map(map_tool_status);
            let output = update
                .fields
                .raw_output
                .as_ref()
                .and_then(|value| value.as_str().map(str::to_owned))
                .or_else(|| {
                    update
                        .fields
                        .content
                        .as_ref()
                        .and_then(|blocks| first_tool_text(blocks))
                })
                .or_else(|| diff_output(update.fields.content.as_deref()));
            let mut events = Vec::new();
            // Later updates carry the real command / path; refresh the row's title.
            if let Some(details) = refresh(&update.fields) {
                events.push(AgentEventKind::ToolCall {
                    call_id: update.tool_call_id.0.to_string(),
                    title: details.title,
                    tool_kind: update.fields.kind.map_or(ToolKind::Other, map_tool_kind),
                    description: details.description,
                    added: details.added,
                    removed: details.removed,
                });
            }
            if let Some(status) = status {
                events.push(AgentEventKind::ToolResult {
                    call_id: update.tool_call_id.0.to_string(),
                    status,
                    output,
                });
            }
            events.extend(compacted);
            events
        }
        SessionUpdate::Plan(plan) => vec![AgentEventKind::Plan {
            entries: plan
                .entries
                .into_iter()
                .map(|entry| PlanEntry {
                    content: entry.content,
                    status: map_plan_status(&entry.status),
                })
                .collect(),
        }],
        // Context occupancy, kept apart from billed tokens (those come with the prompt result).
        SessionUpdate::UsageUpdate(update) => vec![AgentEventKind::ContextUsage {
            used_tokens: update.used,
            window_tokens: update.size,
        }],
        _ => Vec::new(),
    }
}

/// Maps billed ACP prompt-turn usage onto domain [`TokenUsage`].
#[must_use]
pub(crate) fn map_prompt_usage(usage: &Usage) -> TokenUsage {
    TokenUsage {
        input: usage.input_tokens,
        output: usage.output_tokens,
        cache_read: usage.cached_read_tokens.unwrap_or(0),
        cache_write: usage.cached_write_tokens.unwrap_or(0),
    }
}

/// Maps an ACP stop reason onto the domain enum.
#[must_use]
pub(crate) fn map_stop_reason(reason: AcpStopReason) -> StopReason {
    match reason {
        AcpStopReason::MaxTokens => StopReason::MaxTokens,
        AcpStopReason::MaxTurnRequests => StopReason::MaxTurnRequests,
        AcpStopReason::Refusal => StopReason::Refusal,
        AcpStopReason::Cancelled => StopReason::Cancelled,
        // `EndTurn` and any future non_exhaustive variants.
        _ => StopReason::EndTurn,
    }
}

fn text_from_block(block: &ContentBlock) -> Option<String> {
    match block {
        ContentBlock::Text(text) => Some(text.text.clone()),
        _ => None,
    }
}

fn first_tool_text(
    blocks: &[agent_client_protocol::v1::schema::ToolCallContent],
) -> Option<String> {
    for block in blocks {
        if let agent_client_protocol::v1::schema::ToolCallContent::Content(content) = block
            && let Some(text) = text_from_block(&content.content)
        {
            return Some(text);
        }
    }
    None
}

fn map_tool_kind(kind: AcpToolKind) -> ToolKind {
    match kind {
        AcpToolKind::Read => ToolKind::Read,
        AcpToolKind::Edit => ToolKind::Edit,
        AcpToolKind::Delete => ToolKind::Delete,
        AcpToolKind::Move => ToolKind::Move,
        AcpToolKind::Search => ToolKind::Search,
        AcpToolKind::Execute => ToolKind::Execute,
        AcpToolKind::Think => ToolKind::Think,
        AcpToolKind::Fetch => ToolKind::Fetch,
        // `Other`, `SwitchMode`, and future non_exhaustive variants.
        _ => ToolKind::Other,
    }
}

fn map_tool_status(status: AcpStatus) -> ToolCallStatus {
    match status {
        AcpStatus::Pending => ToolCallStatus::Pending,
        AcpStatus::InProgress => ToolCallStatus::InProgress,
        AcpStatus::Completed => ToolCallStatus::Completed,
        // `Failed` and future non_exhaustive variants.
        _ => ToolCallStatus::Failed,
    }
}

fn map_plan_status(status: &AcpPlanStatus) -> PlanEntryStatus {
    match *status {
        AcpPlanStatus::InProgress => PlanEntryStatus::InProgress,
        AcpPlanStatus::Completed => PlanEntryStatus::Completed,
        // `Pending` and future non_exhaustive variants.
        _ => PlanEntryStatus::Pending,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_client_protocol::v1::schema::{ContentChunk, TextContent, UsageUpdate};

    #[test]
    fn maps_assistant_text_chunk() {
        let update = SessionUpdate::AgentMessageChunk(ContentChunk::new(ContentBlock::Text(
            TextContent::new("hi"),
        )));
        let events = map_session_update(update);
        assert_eq!(
            events,
            vec![AgentEventKind::AssistantText { text: "hi".into() }]
        );
    }

    #[test]
    fn maps_stop_reasons() {
        assert_eq!(
            map_stop_reason(AcpStopReason::Cancelled),
            StopReason::Cancelled
        );
        assert_eq!(map_stop_reason(AcpStopReason::EndTurn), StopReason::EndTurn);
    }

    #[test]
    fn usage_update_is_context_occupancy_not_billed_token_usage() {
        let events = map_session_update(SessionUpdate::UsageUpdate(UsageUpdate::new(
            39491, 1_000_000,
        )));
        assert_eq!(
            events,
            vec![AgentEventKind::ContextUsage {
                used_tokens: 39491,
                window_tokens: 1_000_000,
            }]
        );
        assert!(
            events
                .iter()
                .all(|event| !matches!(event, AgentEventKind::Usage { .. }))
        );
    }

    #[test]
    fn maps_prompt_usage_fields() {
        let usage = Usage::new(1540, 1200, 340)
            .cached_read_tokens(10)
            .cached_write_tokens(4);
        assert_eq!(
            map_prompt_usage(&usage),
            TokenUsage {
                input: 1200,
                output: 340,
                cache_read: 10,
                cache_write: 4,
            }
        );
    }
}
