//! Maps ACP session updates and permission requests into domain / port types.
//!
//! Unrecognized or non-content session updates are skipped (no [`AgentEventKind::Error`]) so
//! noise like `available_commands_update` does not flood the timeline. Mapping failures that
//! lose required fields emit [`AgentEventKind::Error`] with a short message.

use super::compaction;
use agent_client_protocol::v1::schema::{
    ContentBlock, PermissionOptionKind as AcpOptionKind, PlanEntryStatus as AcpPlanStatus,
    RequestPermissionRequest, SessionUpdate, StopReason as AcpStopReason,
    ToolCallStatus as AcpStatus, ToolKind as AcpToolKind, Usage,
};
use kas_app::PermissionPrompt;
use kas_domain::{
    AgentEventKind, PermissionOption, PermissionOptionKind, PlanEntry, PlanEntryStatus, StopReason,
    TokenUsage, ToolCallStatus, ToolKind,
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
                });
            let mut events = Vec::new();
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
        // Unmapped updates include `usage_update`: context occupancy, not billed tokens.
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

/// Builds a port permission prompt from an ACP permission request.
#[must_use]
pub(crate) fn map_permission_prompt(request: &RequestPermissionRequest) -> PermissionPrompt {
    let tool_title = request
        .tool_call
        .fields
        .title
        .clone()
        .unwrap_or_else(|| "tool".to_owned());
    let description = request
        .tool_call
        .fields
        .raw_input
        .as_ref()
        .and_then(|value| {
            value
                .get("description")
                .and_then(|item| item.as_str())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| tool_title.clone());
    let options = request
        .options
        .iter()
        .map(|option| PermissionOption {
            id: option.option_id.0.to_string(),
            label: option.name.clone(),
            kind: map_option_kind(option.kind),
        })
        .collect();
    let mcp_server = request
        .tool_call
        .fields
        .name
        .as_deref()
        .and_then(mcp_server_from_tool_name);
    PermissionPrompt {
        tool_title,
        description,
        options,
        mcp_server,
    }
}

/// Extracts the MCP server id from a structured tool name such as `mcp__kas__list_agents`.
///
/// Returns `None` when the name is not an MCP tool identity (never uses the display title).
#[must_use]
pub(crate) fn mcp_server_from_tool_name(name: &str) -> Option<String> {
    let rest = name.strip_prefix("mcp__")?;
    let (server, tool) = rest.split_once("__")?;
    if server.is_empty() || tool.is_empty() {
        return None;
    }
    Some(server.to_owned())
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

fn map_option_kind(kind: AcpOptionKind) -> PermissionOptionKind {
    match kind {
        AcpOptionKind::AllowOnce => PermissionOptionKind::AllowOnce,
        AcpOptionKind::AllowAlways => PermissionOptionKind::AllowAlways,
        AcpOptionKind::RejectAlways => PermissionOptionKind::RejectAlways,
        // `RejectOnce` and future non_exhaustive variants.
        _ => PermissionOptionKind::RejectOnce,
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
    fn usage_update_is_not_billed_token_usage() {
        let events = map_session_update(SessionUpdate::UsageUpdate(UsageUpdate::new(
            39491, 1_000_000,
        )));
        assert_eq!(events, Vec::<AgentEventKind>::new());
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

    #[test]
    fn mcp_server_from_structured_tool_name() {
        assert_eq!(
            mcp_server_from_tool_name("mcp__kas__list_agents").as_deref(),
            Some("kas")
        );
        assert_eq!(
            mcp_server_from_tool_name("mcp__github__list_issues").as_deref(),
            Some("github")
        );
        assert_eq!(mcp_server_from_tool_name("Write"), None);
        assert_eq!(mcp_server_from_tool_name("mcp__kas"), None);
        assert_eq!(mcp_server_from_tool_name("kas: list_agents"), None);
    }
}
