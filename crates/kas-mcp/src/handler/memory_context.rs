//! `get_task_context`: coordinator any project task, worker only the assigned task.

use crate::auth::ToolsetKind;
use crate::format::{app_err, bad_args, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::task_ref::{match_task, task_id};
use crate::handler::tool_prelude::*;
use crate::resolve::{caller_from_ctx, project_scope};
use crate::tools::args::GetTaskContextArgs;
use kas_app::AppError;
use kas_domain::{AgentId, ProjectId, Task, TaskId, current_task};
use std::fmt::Write as _;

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
                Ok(task) => {
                    append_cut_text(&mut text, "Full task description", &task.spec().description);
                    if let Some(decisions) = task.decisions_text() {
                        append_cut_text(&mut text, "All task decisions", &decisions);
                    }
                }
                Err(err) => return Ok(app_err(&err)),
            }
        }
        Ok(text_ok(text))
    }
}

/// The pack budgets the task card; its assignee still gets the whole text.
fn append_cut_text(text: &mut String, heading: &str, whole: &str) {
    if !text.contains(whole) {
        let _ = write!(text, "\n## {heading}\n{whole}");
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
    let id = task_id(app, project, raw).await?;
    match app
        .tasks()
        .get(kas_app::ProjectScope::Project(project), id)
        .await
    {
        Ok(_) => Ok(Ok(id)),
        Err(err) => Ok(Err(app_err(&err))),
    }
}

/// A worker may read any task assigned to it; without an id, the current one.
async fn worker_task(
    app: &crate::app::McpApp,
    project: ProjectId,
    agent: AgentId,
    raw: Option<&str>,
) -> Result<Result<TaskId, CallToolResult>, McpError> {
    let tasks = match app.tasks().list(project).await {
        Ok(tasks) => tasks,
        Err(err) => return Ok(Err(app_err(&err))),
    };
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(current_task(&tasks, agent)
            .map(Task::id)
            .ok_or_else(|| text_ok("no open task")));
    };
    let id = match_task(raw, &tasks).map_err(bad_args)?;
    if !tasks
        .iter()
        .any(|task| task.id() == id && task.assignee() == Some(agent))
    {
        return Ok(Err(app_err(&AppError::NotFound {
            entity: "task",
            id: id.to_string(),
        })));
    }
    Ok(Ok(id))
}

/// The task `agent` is working on, as [`current_task`] picks it.
pub(crate) async fn current_task_id(
    app: &crate::app::McpApp,
    project: ProjectId,
    agent: AgentId,
) -> Result<Option<TaskId>, AppError> {
    let tasks = app.tasks().list(project).await?;
    Ok(current_task(&tasks, agent).map(Task::id))
}
