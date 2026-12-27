//! `get_task_context`: coordinator any project task, worker only the assigned task.

use crate::auth::ToolsetKind;
use crate::format::{app_err, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{caller_from_ctx, parse_task_id, project_scope};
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
        let pack = self
            .app
            .context()
            .build(project_scope(&caller), task_id, None)
            .await;
        let mut text = match pack {
            Ok(pack) => pack.render(),
            Err(err) => return Ok(app_err(&err)),
        };
        if caller.toolset == ToolsetKind::Worker {
            match self.app.tasks().get(project_scope(&caller), task_id).await {
                Ok(task) => append_cut_description(&mut text, &task.spec().description),
                Err(err) => return Ok(app_err(&err)),
            }
        }
        Ok(text_ok(text))
    }
}

/// The pack budgets the task card; its assignee still gets the whole description.
fn append_cut_description(text: &mut String, description: &str) {
    if !text.contains(description) {
        text.push_str("\n## Full task description\n");
        text.push_str(description);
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
    match app
        .tasks()
        .get(kas_app::ProjectScope::Project(project), id)
        .await
    {
        Ok(_) => Ok(Ok(id)),
        Err(err) => Ok(Err(app_err(&err))),
    }
}

/// A worker may read any task assigned to it; without an id, the first one.
async fn worker_task(
    app: &crate::app::McpApp,
    project: ProjectId,
    agent: AgentId,
    raw: Option<&str>,
) -> Result<Result<TaskId, CallToolResult>, McpError> {
    let assigned = match assigned_task_ids(app, project, agent).await {
        Ok(ids) => ids,
        Err(err) => return Ok(Err(app_err(&err))),
    };
    let Some(first) = assigned.first().copied() else {
        return Ok(Err(text_ok("no assigned task")));
    };
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(Ok(first));
    };
    let id = parse_task_id(raw)?;
    if !assigned.contains(&id) {
        return Ok(Err(app_err(&AppError::NotFound {
            entity: "task",
            id: id.to_string(),
        })));
    }
    Ok(Ok(id))
}

/// The first task assigned to `agent`.
pub(crate) async fn assigned_task_id(
    app: &crate::app::McpApp,
    project: ProjectId,
    agent: AgentId,
) -> Result<Option<TaskId>, AppError> {
    Ok(assigned_task_ids(app, project, agent)
        .await?
        .into_iter()
        .next())
}

async fn assigned_task_ids(
    app: &crate::app::McpApp,
    project: ProjectId,
    agent: AgentId,
) -> Result<Vec<TaskId>, AppError> {
    let tasks = app.tasks().list(project).await?;
    Ok(tasks
        .into_iter()
        .filter(|task| task.assignee() == Some(agent))
        .map(|task| task.id())
        .collect())
}
