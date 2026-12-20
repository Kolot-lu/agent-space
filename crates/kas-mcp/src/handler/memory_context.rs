//! `get_task_context`: coordinator any project task, worker only the assigned task.

use crate::auth::ToolsetKind;
use crate::format::{app_err, map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{caller_from_ctx, parse_task_id};
use crate::tools::args::GetTaskContextArgs;
use kas_app::AppError;
use kas_domain::{AgentId, ProjectId, TaskId};

#[tool_router(router = memory_context_router, vis = "pub(crate)")]
impl McpHandler {
    /// Renders the budgeted context pack for a task.
    #[tool(
        description = "Task context pack (task_id required for coordinator; worker defaults to own task)"
    )]
    async fn get_task_context(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetTaskContextArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let task_id = match resolve_context_task(
            &self.app,
            caller.toolset,
            caller.project_id,
            caller.agent_id,
            args.task_id.as_deref(),
        )
        .await?
        {
            Ok(id) => id,
            Err(result) => return Ok(result),
        };
        Ok(map_app_result(
            self.app.context().build(task_id, None).await,
            |pack| text_ok(pack.render()),
        ))
    }
}

async fn resolve_context_task(
    app: &crate::app::McpApp,
    toolset: ToolsetKind,
    project: ProjectId,
    agent: AgentId,
    raw: Option<&str>,
) -> Result<Result<TaskId, CallToolResult>, McpError> {
    match toolset {
        ToolsetKind::Coordinator => coordinator_task(app, project, raw).await,
        ToolsetKind::Worker => worker_task(app, project, agent, raw).await,
    }
}

async fn coordinator_task(
    app: &crate::app::McpApp,
    project: ProjectId,
    raw: Option<&str>,
) -> Result<Result<TaskId, CallToolResult>, McpError> {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(Err(text_err("task_id is required")));
    };
    let id = parse_task_id(raw)?;
    match load_project_task(app, id, project).await {
        Ok(()) => Ok(Ok(id)),
        Err(err) => Ok(Err(app_err(&err))),
    }
}

async fn worker_task(
    app: &crate::app::McpApp,
    project: ProjectId,
    agent: AgentId,
    raw: Option<&str>,
) -> Result<Result<TaskId, CallToolResult>, McpError> {
    let assigned = match assigned_task_id(app, project, agent).await {
        Ok(id) => id,
        Err(err) => return Ok(Err(app_err(&err))),
    };
    let Some(assigned) = assigned else {
        return Ok(Err(text_ok("no assigned task")));
    };
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(Ok(assigned));
    };
    let id = parse_task_id(raw)?;
    if id != assigned {
        return Ok(Err(app_err(&AppError::NotFound {
            entity: "task",
            id: id.to_string(),
        })));
    }
    Ok(Ok(id))
}

pub(crate) async fn assigned_task_id(
    app: &crate::app::McpApp,
    project: ProjectId,
    agent: AgentId,
) -> Result<Option<TaskId>, AppError> {
    let tasks = app.tasks().list(project).await?;
    Ok(tasks
        .into_iter()
        .find(|task| task.assignee() == Some(agent))
        .map(|task| task.id()))
}

async fn load_project_task(
    app: &crate::app::McpApp,
    task_id: TaskId,
    project: ProjectId,
) -> Result<(), AppError> {
    let task = app.tasks().get(task_id).await?;
    if task.project_id() != project {
        return Err(AppError::NotFound {
            entity: "task",
            id: task_id.to_string(),
        });
    }
    Ok(())
}
