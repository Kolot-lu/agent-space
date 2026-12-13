//! Resolve callers and parse tool argument strings into domain types.

use crate::auth::{McpCaller, TokenRegistry, ToolsetKind, extract_bearer};
use crate::format::bad_args;
use axum::http::request::Parts;
use kas_domain::{
    AgentId, AgentKind, AgentName, MessageKind, ModelChoice, ModelId, PermissionMode, ProjectId,
    ProviderId, Recipient, RoleName, TaskCommand, TaskId, TaskTitle,
};
use rmcp::{ErrorData as McpError, RoleServer, service::RequestContext};
use std::str::FromStr;

/// Resolves the bearer-bound caller from the HTTP request parts rmcp injects.
pub(crate) fn caller_from_ctx(
    ctx: &RequestContext<RoleServer>,
    tokens: &TokenRegistry,
) -> Result<McpCaller, McpError> {
    let parts = ctx.extensions.get::<Parts>().ok_or_else(|| {
        McpError::invalid_request("missing HTTP request parts in tool context", None)
    })?;
    let token = extract_bearer(&parts.headers).ok_or_else(|| {
        McpError::invalid_request("missing Authorization bearer in tool context", None)
    })?;
    tokens
        .resolve(token)
        .ok_or_else(|| McpError::invalid_request("unknown bearer token", None))
}

/// Ensures the caller is a coordinator.
pub(crate) fn require_coordinator(caller: &McpCaller) -> Result<(), McpError> {
    if caller.toolset == ToolsetKind::Coordinator {
        Ok(())
    } else {
        Err(McpError::invalid_request(
            "coordinator toolset required",
            None,
        ))
    }
}

/// Ensures the caller is a worker.
pub(crate) fn require_worker(caller: &McpCaller) -> Result<(), McpError> {
    if caller.toolset == ToolsetKind::Worker {
        Ok(())
    } else {
        Err(McpError::invalid_request("worker toolset required", None))
    }
}

/// Resolves the bearer caller and requires the coordinator toolset.
pub(crate) fn require_coord_caller(
    ctx: &RequestContext<RoleServer>,
    tokens: &TokenRegistry,
) -> Result<McpCaller, McpError> {
    let caller = caller_from_ctx(ctx, tokens)?;
    require_coordinator(&caller)?;
    Ok(caller)
}

/// Resolves the bearer caller and requires the worker toolset.
pub(crate) fn require_worker_caller(
    ctx: &RequestContext<RoleServer>,
    tokens: &TokenRegistry,
) -> Result<McpCaller, McpError> {
    let caller = caller_from_ctx(ctx, tokens)?;
    require_worker(&caller)?;
    Ok(caller)
}

/// Parse agent id UUID string.
pub(crate) fn parse_agent_id(raw: &str) -> Result<AgentId, McpError> {
    AgentId::from_str(raw.trim()).map_err(|_| bad_args(format!("invalid agent id: {raw}")))
}

/// Parse task id UUID string.
pub(crate) fn parse_task_id(raw: &str) -> Result<TaskId, McpError> {
    TaskId::from_str(raw.trim()).map_err(|_| bad_args(format!("invalid task id: {raw}")))
}

/// Parse project id (usually taken from caller; kept for completeness).
#[allow(dead_code)]
pub(crate) fn parse_project_id(raw: &str) -> Result<ProjectId, McpError> {
    ProjectId::from_str(raw.trim()).map_err(|_| bad_args(format!("invalid project id: {raw}")))
}

/// `agent:<uuid>`, bare uuid, `role:<name>`, or `broadcast`.
pub(crate) fn parse_recipient(raw: &str) -> Result<Recipient, McpError> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("broadcast") {
        return Ok(Recipient::Broadcast);
    }
    if let Some(name) = raw.strip_prefix("role:") {
        let name = RoleName::new(name.trim()).map_err(|err| bad_args(err.to_string()))?;
        return Ok(Recipient::Role { name });
    }
    let id_str = raw.strip_prefix("agent:").unwrap_or(raw);
    let id = parse_agent_id(id_str)?;
    Ok(Recipient::Agent { id })
}

/// Parse message kind from a `snake_case` label.
pub(crate) fn parse_message_kind(raw: &str) -> Result<MessageKind, McpError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "question" => Ok(MessageKind::Question),
        "answer" => Ok(MessageKind::Answer),
        "handoff" => Ok(MessageKind::Handoff),
        "contract_changed" => Ok(MessageKind::ContractChanged),
        "note" => Ok(MessageKind::Note),
        other => Err(bad_args(format!("unknown message kind: {other}"))),
    }
}

/// Parse permission mode.
pub(crate) fn parse_permission_mode(raw: Option<&str>) -> Result<PermissionMode, McpError> {
    match raw
        .map_or("manual", str::trim)
        .to_ascii_lowercase()
        .as_str()
    {
        "manual" => Ok(PermissionMode::Manual),
        "accept_edits" | "acceptedits" => Ok(PermissionMode::AcceptEdits),
        "auto" => Ok(PermissionMode::Auto),
        other => Err(bad_args(format!("unknown permission mode: {other}"))),
    }
}

/// Parse agent kind (defaults to worker for spawn).
pub(crate) fn parse_agent_kind(raw: Option<&str>) -> Result<AgentKind, McpError> {
    match raw
        .map_or("worker", str::trim)
        .to_ascii_lowercase()
        .as_str()
    {
        "worker" => Ok(AgentKind::Worker),
        "coordinator" => Ok(AgentKind::Coordinator),
        other => Err(bad_args(format!("unknown agent kind: {other}"))),
    }
}

/// Build a [`ModelChoice`] from explicit provider + model ids (no invented defaults).
pub(crate) fn parse_model(provider: &str, model: &str) -> Result<ModelChoice, McpError> {
    let provider = ProviderId::new(provider.trim()).map_err(|err| bad_args(err.to_string()))?;
    let model = ModelId::new(model.trim()).map_err(|err| bad_args(err.to_string()))?;
    Ok(ModelChoice {
        provider,
        model,
        reasoning_effort: None,
    })
}

/// Parse validated agent name.
pub(crate) fn parse_agent_name(raw: &str) -> Result<AgentName, McpError> {
    AgentName::new(raw.trim()).map_err(|err| bad_args(err.to_string()))
}

/// Parse validated role name.
pub(crate) fn parse_role_name(raw: &str) -> Result<RoleName, McpError> {
    RoleName::new(raw.trim()).map_err(|err| bad_args(err.to_string()))
}

/// Parse validated task title.
pub(crate) fn parse_task_title(raw: &str) -> Result<TaskTitle, McpError> {
    TaskTitle::new(raw.trim()).map_err(|err| bad_args(err.to_string()))
}

/// Parse task workflow command.
pub(crate) fn parse_task_command(raw: &str) -> Result<TaskCommand, McpError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "start" => Ok(TaskCommand::Start),
        "submit_for_review" | "submit" => Ok(TaskCommand::SubmitForReview),
        "approve" => Ok(TaskCommand::Approve),
        "request_changes" => Ok(TaskCommand::RequestChanges),
        "block" => Ok(TaskCommand::Block),
        "unblock" => Ok(TaskCommand::Unblock),
        other => Err(bad_args(format!("unknown task command: {other}"))),
    }
}
