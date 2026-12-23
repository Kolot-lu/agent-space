//! Shared helpers for coordinator MCP tools.

use crate::format::{bad_args, format_agent, format_task, map_app_result, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{
    parse_agent_id, parse_model_choice, parse_reasoning_effort, project_scope, require_coord_caller,
};
use crate::tools::args::{AgentRefArgs, SpawnAgentArgs};
use kas_app::{AppError, ApproveOutcome};
use kas_domain::{Agent, AgentKind, ModelChoice, Task};

pub(super) use super::review_text::{
    format_checkpoint_diff, format_rollback_outcome, format_task_checkpoints, format_task_review,
};

#[derive(Clone, Copy)]
pub(super) enum AgentControl {
    Pause,
    Resume,
    Stop,
    Sleep,
}

impl AgentControl {
    pub(super) fn verb(self) -> &'static str {
        match self {
            Self::Pause => "paused",
            Self::Resume => "resumed",
            Self::Stop => "stopped",
            Self::Sleep => "put to sleep",
        }
    }
}

pub(super) async fn run_agent_control(
    handler: &McpHandler,
    ctx: &RequestContext<RoleServer>,
    args: &AgentRefArgs,
    control: AgentControl,
) -> Result<CallToolResult, McpError> {
    let caller = require_coord_caller(ctx, &handler.tokens)?;
    let id = parse_agent_id(&args.agent)?;
    let scope = project_scope(&caller);
    let result = match control {
        AgentControl::Pause => handler.app.agents().pause(scope, id).await,
        AgentControl::Resume => handler.app.agents().resume(scope, id).await,
        AgentControl::Stop => handler.app.agents().stop(scope, id).await,
        AgentControl::Sleep => handler.app.agents().sleep(scope, id).await,
    };
    Ok(map_formatted_agent(control.verb(), result))
}

pub(super) fn map_formatted_agent(verb: &str, result: Result<Agent, AppError>) -> CallToolResult {
    map_app_result(result, |agent| {
        text_ok(format!("{verb} {}", format_agent(&agent)))
    })
}

pub(super) fn map_formatted_task(verb: &str, result: Result<Task, AppError>) -> CallToolResult {
    map_app_result(result, |task| {
        text_ok(format!("{verb} {}", format_task(&task)))
    })
}

pub(super) fn map_approve_outcome(result: Result<ApproveOutcome, AppError>) -> CallToolResult {
    map_app_result(result, |outcome| {
        text_ok(super::review_text::format_approve_outcome(&outcome))
    })
}

pub(super) fn resolve_spawn_model(
    app: &crate::app::McpApp,
    project: kas_domain::ProjectId,
    role: &kas_domain::RoleName,
    kind: AgentKind,
    args: &SpawnAgentArgs,
) -> Result<ModelChoice, McpError> {
    let effort = parse_reasoning_effort(args.reasoning_effort.as_deref())?;
    let mut choice = if let Some(model) = args.model.as_deref() {
        let provider = args
            .provider
            .as_deref()
            .ok_or_else(|| bad_args("provider is required when model is set"))?;
        parse_model_choice(provider, model, None)?
    } else {
        let for_coordinator = matches!(kind, AgentKind::Coordinator);
        app.settings().resolve(for_coordinator, project, role, None)
    };
    if effort.is_some() {
        choice.reasoning_effort = effort;
    }
    Ok(choice)
}
