//! Prompt-turn execution for the scripted fake agent.

use crate::compaction;
use crate::script::{PermissionScript, UpdateScript, UsageScript, match_turn};
use agent_client_protocol::v1::schema::{
    ContentBlock, EmbeddedResourceResource, PermissionOption, PermissionOptionId,
    PermissionOptionKind, PromptRequest, RequestPermissionOutcome, RequestPermissionRequest,
    SessionId, SessionNotification, SessionUpdate, StopReason, TextContent, ToolCallLocation,
    ToolCallUpdate, ToolCallUpdateFields, ToolKind, UsageUpdate,
};
use agent_client_protocol::{Client, Result};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::Mutex;

use crate::script::Script;

pub(crate) struct AgentState {
    pub(crate) script: Script,
    pub(crate) used_turns: Mutex<Vec<bool>>,
    pub(crate) cancelled: AtomicBool,
    /// Bearer token extracted from `session/new`'s `mcpServers`, if any was sent.
    pub(crate) mcp_bearer_token: Mutex<Option<String>>,
    /// `(configId, value)` pairs from `session/set_config_option`, oldest first.
    pub(crate) config_options: Mutex<Vec<(String, String)>>,
}

pub(crate) async fn run_prompt_turn(
    state: Arc<AgentState>,
    request: PromptRequest,
    cx: agent_client_protocol::v1::ConnectionTo<Client>,
) -> Result<(StopReason, Option<UsageScript>)> {
    state.cancelled.store(false, Ordering::SeqCst);
    let text = prompt_text(&request);
    let turn = {
        let mut used = state.used_turns.lock().await;
        match_turn(&state.script.turns, &mut used, &text).cloned()
    };
    let Some(turn) = turn else {
        return Ok((StopReason::EndTurn, None));
    };
    let session_id = request.session_id.clone();
    if turn.echo_blocks {
        notify_text_chunk(&cx, &session_id, &describe_blocks(&request.prompt), true)?;
    }
    let finished = if let Some(permission) = &turn.permission {
        if state.cancelled.load(Ordering::SeqCst) {
            return Ok((StopReason::Cancelled, None));
        }
        if let Some(server) = &permission.announced_mcp {
            announce_mcp_call(&cx, &session_id, server)?;
        }
        let outcome = cx
            .send_request(build_permission_request(session_id.clone(), permission))
            .block_task()
            .await;
        match outcome {
            Ok(response) => {
                if matches!(response.outcome, RequestPermissionOutcome::Cancelled)
                    || state.cancelled.load(Ordering::SeqCst)
                {
                    return Ok((StopReason::Cancelled, None));
                }
            }
            Err(_) => return Ok((StopReason::Cancelled, None)),
        }
        emit_updates(
            &cx,
            &session_id,
            &turn.after_permission,
            &state.cancelled,
            &state.mcp_bearer_token,
        )
        .await?
    } else {
        emit_updates(
            &cx,
            &session_id,
            &turn.updates,
            &state.cancelled,
            &state.mcp_bearer_token,
        )
        .await?
    };
    if matches!(finished, Some(StopReason::Cancelled)) || state.cancelled.load(Ordering::SeqCst) {
        return Ok((StopReason::Cancelled, None));
    }
    if let Some(usage) = &turn.usage {
        notify_usage(&cx, &session_id, usage)?;
    }
    Ok((finished.unwrap_or(StopReason::EndTurn), turn.usage.clone()))
}

fn describe_blocks(blocks: &[ContentBlock]) -> String {
    let kinds = blocks
        .iter()
        .map(|block| match block {
            ContentBlock::Text(_) => "text".to_owned(),
            ContentBlock::Image(image) => format!("image({})", image.mime_type),
            ContentBlock::Resource(resource) => match &resource.resource {
                EmbeddedResourceResource::TextResourceContents(text) => {
                    format!("resource({})", text.mime_type.as_deref().unwrap_or(""))
                }
                _ => "resource".to_owned(),
            },
            _ => "other".to_owned(),
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("blocks: {kinds}")
}

pub(crate) fn prompt_text(request: &PromptRequest) -> String {
    prompt_blocks_text(&request.prompt)
}

pub(crate) fn prompt_blocks_text(blocks: &[ContentBlock]) -> String {
    let mut out = String::new();
    for block in blocks {
        if let ContentBlock::Text(text) = block {
            out.push_str(&text.text);
        }
    }
    out
}

fn announce_mcp_call(
    cx: &agent_client_protocol::v1::ConnectionTo<Client>,
    session_id: &SessionId,
    server: &str,
) -> Result<()> {
    let fields = ToolCallUpdateFields::new().raw_input(Some(serde_json::json!({
        "providerIdentifier": server,
        "toolName": "send_message",
        "args": {},
    })));
    cx.send_notification(SessionNotification::new(
        session_id.clone(),
        SessionUpdate::ToolCallUpdate(ToolCallUpdate::new("fake-tool-1", fields)),
    ))?;
    Ok(())
}

fn build_permission_request(
    session_id: SessionId,
    permission: &PermissionScript,
) -> RequestPermissionRequest {
    let mut fields = ToolCallUpdateFields::new()
        .title(Some(permission.tool_title.clone()))
        .kind(Some(ToolKind::Edit))
        .raw_input(Some(serde_json::json!({
            "description": permission.description,
        })));
    if let Some(name) = &permission.tool_name {
        fields = fields.name(Some(name.clone()));
    }
    if let Some(path) = &permission.path {
        fields = fields.locations(Some(vec![ToolCallLocation::new(path.as_str())]));
    }
    let tool_call = ToolCallUpdate::new("fake-tool-1", fields);
    let options = permission
        .options
        .iter()
        .map(|option| {
            PermissionOption::new(
                PermissionOptionId::new(option.id.as_str()),
                option.label.clone(),
                parse_option_kind(&option.kind),
            )
        })
        .collect();
    RequestPermissionRequest::new(session_id, tool_call, options)
}

fn parse_option_kind(kind: &str) -> PermissionOptionKind {
    match kind {
        "allow_always" => PermissionOptionKind::AllowAlways,
        "reject_once" => PermissionOptionKind::RejectOnce,
        "reject_always" => PermissionOptionKind::RejectAlways,
        _ => PermissionOptionKind::AllowOnce,
    }
}

fn parse_stop_reason(value: &str) -> StopReason {
    match value {
        "max_tokens" => StopReason::MaxTokens,
        "max_turn_requests" => StopReason::MaxTurnRequests,
        "refusal" => StopReason::Refusal,
        "cancelled" => StopReason::Cancelled,
        _ => StopReason::EndTurn,
    }
}

async fn emit_updates(
    cx: &agent_client_protocol::v1::ConnectionTo<Client>,
    session_id: &SessionId,
    updates: &[UpdateScript],
    cancelled: &AtomicBool,
    mcp_bearer_token: &Mutex<Option<String>>,
) -> Result<Option<StopReason>> {
    for update in updates {
        if cancelled.load(Ordering::SeqCst) {
            return Ok(Some(StopReason::Cancelled));
        }
        let delay_ms = match update {
            UpdateScript::AssistantText { delay_ms, .. }
            | UpdateScript::Thought { delay_ms, .. }
            | UpdateScript::EchoMcpToken { delay_ms }
            | UpdateScript::TurnFinished { delay_ms, .. }
            | UpdateScript::ToolResult { delay_ms, .. }
            | UpdateScript::Compaction { delay_ms, .. }
            | UpdateScript::LegacyCompaction { delay_ms } => *delay_ms,
        };
        if delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
            if cancelled.load(Ordering::SeqCst) {
                return Ok(Some(StopReason::Cancelled));
            }
        }
        match update {
            UpdateScript::AssistantText { text, .. } => {
                notify_text_chunk(cx, session_id, text, true)?;
            }
            UpdateScript::Thought { text, .. } => {
                notify_text_chunk(cx, session_id, text, false)?;
            }
            UpdateScript::EchoMcpToken { .. } => {
                let token = mcp_bearer_token.lock().await.clone().unwrap_or_default();
                notify_text_chunk(cx, session_id, &token, true)?;
            }
            UpdateScript::TurnFinished { stop_reason, .. } => {
                return Ok(Some(parse_stop_reason(stop_reason)));
            }
            UpdateScript::ToolResult { text, .. } => {
                notify_tool_result(cx, session_id, text)?;
            }
            UpdateScript::Compaction { status, .. } => {
                compaction::notify_update(cx, session_id, status.as_deref())?;
                compaction::settle(cx, session_id).await;
            }
            UpdateScript::LegacyCompaction { .. } => {
                compaction::notify_legacy(cx, session_id)?;
                compaction::settle(cx, session_id).await;
            }
        }
    }
    Ok(None)
}

pub(crate) fn notify_text_chunk(
    cx: &agent_client_protocol::v1::ConnectionTo<Client>,
    session_id: &SessionId,
    text: &str,
    as_message: bool,
) -> Result<()> {
    let chunk = agent_client_protocol::v1::schema::ContentChunk::new(ContentBlock::Text(
        TextContent::new(text.to_owned()),
    ));
    let update = if as_message {
        SessionUpdate::AgentMessageChunk(chunk)
    } else {
        SessionUpdate::AgentThoughtChunk(chunk)
    };
    cx.send_notification(SessionNotification::new(session_id.clone(), update))
}

fn notify_tool_result(
    cx: &agent_client_protocol::v1::ConnectionTo<Client>,
    session_id: &SessionId,
    text: &str,
) -> Result<()> {
    let call = ToolCallUpdate::new(
        "fake-tool-echo",
        ToolCallUpdateFields::new()
            .title(Some("echo".into()))
            .kind(Some(ToolKind::Other))
            .status(Some(
                agent_client_protocol::v1::schema::ToolCallStatus::Completed,
            ))
            .raw_output(Some(serde_json::Value::String(text.to_owned()))),
    );
    cx.send_notification(SessionNotification::new(
        session_id.clone(),
        SessionUpdate::ToolCallUpdate(call),
    ))
}

fn notify_usage(
    cx: &agent_client_protocol::v1::ConnectionTo<Client>,
    session_id: &SessionId,
    usage: &UsageScript,
) -> Result<()> {
    let used = usage.input;
    let size = usage
        .input
        .saturating_add(usage.output)
        .saturating_add(usage.cache_read)
        .saturating_add(usage.cache_write)
        .max(1);
    cx.send_notification(SessionNotification::new(
        session_id.clone(),
        SessionUpdate::UsageUpdate(UsageUpdate::new(used, size)),
    ))
}
