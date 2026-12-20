//! Coordinator task workflow MCP tools.

use super::helpers::{
    format_task_review, map_approve_outcome, map_formatted_task, require_project_task,
    with_scoped_task,
};
use crate::format::{app_err, map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{
    parse_agent_id, parse_role_name, parse_task_command, parse_task_id, parse_task_title,
    require_coord_caller,
};
use crate::tools::args::{AssignTaskArgs, CreateTaskArgs, GetTaskReviewArgs, UpdateTaskArgs};
use kas_domain::{TaskCommand, TaskSpec};

#[tool_router(router = coord_tasks_router, vis = "pub(crate)")]
impl McpHandler {
    /// Creates a task in the project.
    #[tool(description = "Create a task (title, role, description?, phase?, nodes?, estimate?)")]
    async fn create_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CreateTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let title = parse_task_title(&args.title)?;
        let role = parse_role_name(&args.role)?;
        let spec = TaskSpec {
            description: args.description.unwrap_or_default(),
            ..TaskSpec::default()
        };
        let created = self
            .app
            .tasks()
            .create(caller.project_id, title, spec, role)
            .await;
        let task = match created {
            Ok(task) => task,
            Err(err) => return Ok(app_err(&err)),
        };
        if args.phase.is_some() || args.nodes.is_some() || args.estimate.is_some() {
            let planned = crate::handler::plan_task::apply_task_plan(
                self,
                caller.project_id,
                &task.id().to_string(),
                args.phase.as_deref(),
                args.nodes.as_deref(),
                args.estimate.as_ref(),
            )
            .await?;
            if planned.is_error.unwrap_or(false) {
                return Ok(planned);
            }
        }
        Ok(map_formatted_task("created", Ok(task)))
    }

    /// Applies a workflow command to a task.
    #[tool(
        description = "Update a task with a workflow command (start, submit_for_review, approve, request_changes, block, unblock). request_changes requires comment."
    )]
    async fn update_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<UpdateTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let id = parse_task_id(&args.task)?;
        let command = parse_task_command(&args.command)?;
        if let Err(err) = require_project_task(&self.app, id, caller.project_id).await {
            return Ok(app_err(&err));
        }
        match command {
            TaskCommand::Approve => Ok(map_approve_outcome(self.app.review().approve(id).await)),
            TaskCommand::RequestChanges => {
                let Some(comment) = args.comment else {
                    return Ok(text_err("request_changes requires a comment argument"));
                };
                Ok(map_formatted_task(
                    "sent back",
                    self.app.review().send_back(id, comment).await,
                ))
            }
            other => Ok(map_formatted_task(
                "updated",
                self.app.tasks().apply(id, other).await,
            )),
        }
    }

    /// Short text summary of a task's branch review.
    #[tool(description = "Get a short review summary for a task (branch, files, conflicts)")]
    async fn get_task_review(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetTaskReviewArgs>,
    ) -> Result<CallToolResult, McpError> {
        with_scoped_task(self, &ctx, &args.task, |id| async move {
            map_app_result(self.app.review().get(id).await, |review| {
                text_ok(format_task_review(&review))
            })
        })
        .await
    }

    /// Assigns or clears a task assignee.
    #[tool(description = "Assign a task to an agent (or clear assignee)")]
    async fn assign_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AssignTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let id = parse_task_id(&args.task)?;
        let assignee = match args
            .agent
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw) => Some(parse_agent_id(raw)?),
            None => None,
        };
        match self.app.tasks().assign(id, assignee).await {
            Ok(task) => {
                Ok(assigned_with_context(&self.app, &task, assignee, caller.agent_id).await)
            }
            Err(err) => Ok(app_err(&err)),
        }
    }
}

async fn assigned_with_context(
    app: &crate::app::McpApp,
    task: &kas_domain::Task,
    assignee: Option<kas_domain::AgentId>,
    from: kas_domain::AgentId,
) -> CallToolResult {
    let mut text = format!("assigned {}", crate::format::format_task(task));
    let Some(agent) = assignee else {
        return text_ok(text);
    };
    match deliver_task_context(app, task, agent, from).await {
        Ok(()) => text_ok(text),
        Err(note) => {
            text.push('\n');
            text.push_str(&note);
            text_ok(text)
        }
    }
}

async fn deliver_task_context(
    app: &crate::app::McpApp,
    task: &kas_domain::Task,
    assignee: kas_domain::AgentId,
    from: kas_domain::AgentId,
) -> Result<(), String> {
    let pack = app
        .context()
        .build(task.id(), None)
        .await
        .map_err(|err| format!("note: context pack not delivered ({err})"))?;
    let heading = format!("Task context for {}", task.title());
    let body = format!("{heading}\n{}", pack.render());
    app.mailbox()
        .send(
            task.project_id(),
            kas_domain::Sender::Agent { id: from },
            kas_domain::Recipient::Agent { id: assignee },
            kas_domain::MessageKind::Note,
            heading,
            body,
            None,
        )
        .await
        .map_err(|err| format!("note: context pack not delivered ({err})"))?;
    Ok(())
}
