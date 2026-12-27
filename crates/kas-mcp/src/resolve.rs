//! Resolve callers from MCP request context.

use crate::auth::{McpCaller, TokenRegistry, ToolsetKind, extract_bearer};
use axum::http::request::Parts;
use kas_app::ProjectScope;
use kas_domain::AgentId;
use rmcp::{ErrorData as McpError, RoleServer, service::RequestContext};

pub(crate) use crate::resolve_ids::{parse_phase_id, parse_plan_node_id, resolve_prefixed_id};
pub(crate) use crate::resolve_parse::{
    DEFAULT_LIST_LIMIT, capped_limit, format_permission_mode, parse_agent_id, parse_agent_kind,
    parse_agent_name, parse_attachment_id, parse_command_class, parse_command_id,
    parse_isolation_mode, parse_memory_record_id, parse_message_id, parse_message_kind,
    parse_model_choice, parse_permission_mode, parse_reasoning_effort, parse_recipient,
    parse_role_name, parse_task_command, parse_task_id, parse_task_title, parse_wait_mode,
    permission_mode_rank,
};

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

/// Project scope bound to the bearer token.
pub(crate) fn project_scope(caller: &McpCaller) -> ProjectScope {
    ProjectScope::Project(caller.project_id)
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

/// Coordinator caller plus a parsed agent id from a tool argument.
pub(crate) fn require_coord_agent(
    ctx: &RequestContext<RoleServer>,
    tokens: &TokenRegistry,
    agent: &str,
) -> Result<(McpCaller, AgentId), McpError> {
    let caller = require_coord_caller(ctx, tokens)?;
    let id = parse_agent_id(agent)?;
    Ok((caller, id))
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
