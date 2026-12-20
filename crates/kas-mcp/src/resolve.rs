//! Resolve callers and parse tool argument strings into domain types.

use crate::auth::{McpCaller, TokenRegistry, ToolsetKind, extract_bearer};
use crate::format::bad_args;
use axum::http::request::Parts;
use kas_app::ProjectScope;
use kas_domain::{
    AgentId, AgentKind, AgentName, AttachmentId, CommandClass, CommandId, IsolationMode,
    MemoryRecordId, MessageKind, ModelChoice, ModelId, PermissionMode, ProjectId, ProviderId,
    ReasoningEffort, Recipient, RoleName, TaskCommand, TaskId, TaskTitle, WaitMode,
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

/// Parse agent id UUID string.
pub(crate) fn parse_agent_id(raw: &str) -> Result<AgentId, McpError> {
    AgentId::from_str(raw.trim()).map_err(|_| bad_args(format!("invalid agent id: {raw}")))
}

/// Parse command-run id UUID string.
pub(crate) fn parse_command_id(raw: &str) -> Result<CommandId, McpError> {
    CommandId::from_str(raw.trim()).map_err(|_| bad_args(format!("invalid command id: {raw}")))
}

/// Parse attachment id UUID string.
pub(crate) fn parse_attachment_id(raw: &str) -> Result<AttachmentId, McpError> {
    AttachmentId::from_str(raw.trim())
        .map_err(|_| bad_args(format!("invalid attachment id: {raw}")))
}

/// Parse memory record id UUID string.
pub(crate) fn parse_memory_record_id(raw: &str) -> Result<MemoryRecordId, McpError> {
    MemoryRecordId::from_str(raw.trim())
        .map_err(|_| bad_args(format!("invalid memory record id: {raw}")))
}

/// Parse optional command class (`test` / `e2e` / `build` / `server` / `other`).
pub(crate) fn parse_command_class(raw: Option<&str>) -> Result<Option<CommandClass>, McpError> {
    match raw.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(None),
        Some("test") => Ok(Some(CommandClass::Test)),
        Some("e2e") => Ok(Some(CommandClass::E2e)),
        Some("build") => Ok(Some(CommandClass::Build)),
        Some("server") => Ok(Some(CommandClass::Server)),
        Some("other") => Ok(Some(CommandClass::Other)),
        Some(other) => Err(bad_args(format!(
            "invalid command class `{other}` (expected test|e2e|build|server|other)"
        ))),
    }
}

/// Parse wait mode; omitted/`notify` → Notify, `detached` → Detached.
pub(crate) fn parse_wait_mode(raw: Option<&str>) -> Result<WaitMode, McpError> {
    match raw.map(str::trim).filter(|value| !value.is_empty()) {
        None | Some("notify") => Ok(WaitMode::Notify),
        Some("detached") => Ok(WaitMode::Detached),
        Some(other) => Err(bad_args(format!(
            "invalid wait mode `{other}` (expected notify|detached)"
        ))),
    }
}

/// Parse task id UUID string.
pub(crate) fn parse_task_id(raw: &str) -> Result<TaskId, McpError> {
    TaskId::from_str(raw.trim()).map_err(|_| bad_args(format!("invalid task id: {raw}")))
}

pub(crate) use crate::resolve_ids::{
    parse_phase_id, parse_plan_node_id, resolve_prefixed_id, short_id,
};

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

/// Build a [`ModelChoice`] including optional reasoning effort.
pub(crate) fn parse_model_choice(
    provider: &str,
    model: &str,
    reasoning_effort: Option<&str>,
) -> Result<ModelChoice, McpError> {
    let provider = ProviderId::new(provider.trim()).map_err(|err| bad_args(err.to_string()))?;
    let model = ModelId::new(model.trim()).map_err(|err| bad_args(err.to_string()))?;
    let reasoning_effort = parse_reasoning_effort(reasoning_effort)?;
    Ok(ModelChoice {
        provider,
        model,
        reasoning_effort,
    })
}

/// Parse optional reasoning effort.
pub(crate) fn parse_reasoning_effort(
    raw: Option<&str>,
) -> Result<Option<ReasoningEffort>, McpError> {
    match raw.map(str::trim).filter(|text| !text.is_empty()) {
        None => Ok(None),
        Some(text) => Ok(Some(
            ReasoningEffort::new(text).map_err(|err| bad_args(err.to_string()))?,
        )),
    }
}

/// Parse isolation mode (`in_place` / `worktrees`).
pub(crate) fn parse_isolation_mode(raw: &str) -> Result<IsolationMode, McpError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "in_place" | "inplace" => Ok(IsolationMode::InPlace),
        "worktrees" | "worktree" => Ok(IsolationMode::Worktrees),
        other => Err(bad_args(format!("unknown isolation mode: {other}"))),
    }
}

/// Cap for list-style tool limits (messages, agent output).
pub(crate) const MAX_LIST_LIMIT: usize = 500;

/// Default page size when a list limit is omitted.
pub(crate) const DEFAULT_LIST_LIMIT: usize = 50;

/// Parses an optional limit with default/max caps.
pub(crate) fn capped_limit(raw: Option<u32>, default: usize) -> usize {
    raw.map_or(default, |value| {
        usize::try_from(value)
            .unwrap_or(MAX_LIST_LIMIT)
            .clamp(1, MAX_LIST_LIMIT)
    })
}

/// Permission-mode autonomy rank (higher = more automatic).
pub(crate) fn permission_mode_rank(mode: PermissionMode) -> u8 {
    match mode {
        PermissionMode::Manual => 0,
        PermissionMode::AcceptEdits => 1,
        PermissionMode::Auto => 2,
    }
}

/// Snake-case label for a permission mode.
pub(crate) fn format_permission_mode(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Manual => "manual",
        PermissionMode::AcceptEdits => "accept_edits",
        PermissionMode::Auto => "auto",
    }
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
