//! Visibility and caller helpers for command-queue MCP tools.

use crate::auth::{McpCaller, TokenRegistry, ToolsetKind};
use crate::format::app_err;
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::parse_command_id;
use kas_app::AppError;
use kas_domain::{CommandId, CommandRun, Killer};

/// Outcome of resolving a caller + command id with visibility checks.
pub(super) enum VisibleId {
    /// Caller may see this run.
    Ready(McpCaller, CommandId),
    /// Visibility or not-found as a tool reply.
    Reply(CallToolResult),
    /// Auth / parse failure.
    Fail(McpError),
}

/// Parses the caller from the request context and the command id.
pub(super) fn caller_and_id(
    handler: &McpHandler,
    ctx: &RequestContext<RoleServer>,
    raw_id: &str,
) -> Result<(McpCaller, CommandId), McpError> {
    Ok((
        crate::resolve::caller_from_ctx(ctx, &handler.tokens)?,
        parse_command_id(raw_id)?,
    ))
}

/// Resolves a visible command id using `resolve_caller` (any caller vs coordinator-only).
pub(super) fn visible_id(
    handler: &McpHandler,
    ctx: &RequestContext<RoleServer>,
    raw_id: &str,
    resolve_caller: impl FnOnce(
        &RequestContext<RoleServer>,
        &TokenRegistry,
    ) -> Result<McpCaller, McpError>,
) -> VisibleId {
    let caller = match resolve_caller(ctx, &handler.tokens) {
        Ok(caller) => caller,
        Err(err) => return VisibleId::Fail(err),
    };
    let id = match parse_command_id(raw_id) {
        Ok(id) => id,
        Err(err) => return VisibleId::Fail(err),
    };
    match visible_run(handler, &caller, id) {
        Ok(_) => VisibleId::Ready(caller, id),
        Err(err) => VisibleId::Reply(app_err(&err)),
    }
}

/// Loads a run the caller is allowed to see (project + worker ownership).
pub(super) fn visible_run(
    handler: &McpHandler,
    caller: &McpCaller,
    id: CommandId,
) -> Result<CommandRun, AppError> {
    let run = handler.app.commands().get(id)?;
    if run.project() != caller.project_id {
        return Err(not_found(id));
    }
    if caller.toolset == ToolsetKind::Worker && run.agent() != Some(caller.agent_id) {
        return Err(not_found(id));
    }
    Ok(run)
}

fn not_found(id: CommandId) -> AppError {
    AppError::NotFound {
        entity: "command",
        id: id.to_string(),
    }
}

/// Killer identity for kill/cancel based on the caller's toolset.
pub(super) fn killer_for(caller: &McpCaller) -> Killer {
    match caller.toolset {
        ToolsetKind::Coordinator => Killer::Coordinator(caller.agent_id),
        ToolsetKind::Worker => Killer::Agent(caller.agent_id),
    }
}
