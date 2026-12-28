//! Coordinator task workflow MCP tools.

use super::helpers::{format_task_review, map_approve_outcome, map_formatted_task};
use super::review_text::format_done_merges;
use crate::format::{app_err, map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::task_ref::task_id;
use crate::handler::tool_prelude::*;
use crate::resolve::{
    parse_agent_id, parse_role_name, parse_task_command, parse_task_title, project_scope,
    require_coord_caller,
};
use crate::tools::args::{
    AddTaskDecisionArgs, AssignTaskArgs, CreateTaskArgs, EditTaskArgs, GetTaskReviewArgs,
    LinkTasksArgs, RemoveTaskDecisionArgs, UpdateTaskArgs,
};
use kas_app::{CancelledTask, EditedTask};
use kas_domain::{Sender, TaskCommand, TaskLinkKind, TaskSpec};

#[tool_router(router = coord_tasks_router, vis = "pub(crate)")]
impl McpHandler {
    /// Creates a task in the project.
    #[tool(description = "Create a task (title, role, description?, phase?, nodes?, estimate?)")]
    async fn create_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CreateTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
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
        description = "Update a task with a workflow command (start, submit_for_review, approve, request_changes, block, unblock, cancel, reopen). approve merges the handed-in commit into the default branch of each repository; close_without_merge=true closes it without a merge. request_changes requires comment. cancel gives up a task that is not done (comment: the reason), so nothing of it is merged; reopen brings it back as todo without assignee."
    )]
    async fn update_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<UpdateTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let id = task_id(&self.app, caller.project_id, &args.task).await?;
        let command = parse_task_command(&args.command)?;
        let scope = project_scope(&caller);
        if args.close_without_merge && command != TaskCommand::Approve {
            return Ok(text_err("close_without_merge goes with approve only"));
        }
        match command {
            TaskCommand::Approve if args.close_without_merge => Ok(map_app_result(
                self.app.review().close_without_merge(scope, id).await,
                |closed| text_ok(format_done_merges(&closed)),
            )),
            TaskCommand::Approve => Ok(map_approve_outcome(
                self.app.review().approve(scope, id).await,
            )),
            TaskCommand::Cancel => {
                let by = Sender::Agent {
                    id: caller.agent_id,
                };
                Ok(map_app_result(
                    self.app
                        .review()
                        .cancel_task(scope, id, args.comment, by)
                        .await,
                    |cancelled| text_ok(cancelled_text(&cancelled)),
                ))
            }
            TaskCommand::Reopen => Ok(map_formatted_task(
                "reopened",
                self.app.review().reopen_task(scope, id).await,
            )),
            TaskCommand::RequestChanges => {
                let Some(comment) = args.comment else {
                    return Ok(text_err("request_changes requires a comment argument"));
                };
                Ok(map_formatted_task(
                    "sent back",
                    self.app.review().send_back(scope, id, comment).await,
                ))
            }
            other => Ok(map_formatted_task(
                "updated",
                self.app.tasks().apply(scope, id, other).await,
            )),
        }
    }

    /// Changes a task's title or description.
    #[tool(
        description = "Change the title and/or description of a task that is not done. A field that is left out stays. The assignee is told what changed."
    )]
    async fn edit_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<EditTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        let id = task_id(&self.app, caller.project_id, &args.task).await?;
        let title = args.title.as_deref().map(parse_task_title).transpose()?;
        if title.is_none() && args.description.is_none() {
            return Ok(text_err("give a title, a description or both"));
        }
        let by = Sender::Agent {
            id: caller.agent_id,
        };
        Ok(map_app_result(
            self.app
                .review()
                .edit_task(project_scope(&caller), id, title, args.description, by)
                .await,
            |edited| text_ok(edited_text(&edited)),
        ))
    }

    /// Records a decision about a task.
    #[tool(
        description = "Add a decision to a task that is not done: something settled after it was written, such as the approved plan or a change to it. It is part of the task's context and review, and the assignee is told."
    )]
    async fn add_task_decision(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AddTaskDecisionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        let id = task_id(&self.app, caller.project_id, &args.task).await?;
        let by = Sender::Agent {
            id: caller.agent_id,
        };
        Ok(map_app_result(
            self.app
                .review()
                .add_decision(project_scope(&caller), id, &args.text, by)
                .await,
            |task| text_ok(format!("decision {} added", task.decisions().len())),
        ))
    }

    /// Takes back a decision of a task.
    #[tool(description = "Remove a task's decision by its number; the later ones move up")]
    async fn remove_task_decision(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<RemoveTaskDecisionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        let id = task_id(&self.app, caller.project_id, &args.task).await?;
        let by = Sender::Agent {
            id: caller.agent_id,
        };
        Ok(map_app_result(
            self.app
                .review()
                .remove_decision(project_scope(&caller), id, args.number, by)
                .await,
            |task| {
                let left = task.decisions_text().unwrap_or_else(|| "none left".into());
                text_ok(format!("decision {} removed\n{left}", args.number))
            },
        ))
    }

    /// Links two tasks of the project.
    #[tool(
        description = "Link two tasks: task needs other, belongs with other, or is a follow_up_of other. remove=true takes the link away. The links are information and do not stop an agent from starting."
    )]
    async fn link_tasks(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<LinkTasksArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        let kind = match args.kind.trim() {
            "needs" => TaskLinkKind::Needs,
            "with" => TaskLinkKind::With,
            "follow_up_of" => TaskLinkKind::FollowUpOf,
            other => {
                return Ok(text_err(format!(
                    "unknown kind `{other}`: needs, with or follow_up_of"
                )));
            }
        };
        let id = task_id(&self.app, caller.project_id, &args.task).await?;
        let other = task_id(&self.app, caller.project_id, &args.other).await?;
        let done = if args.remove { "unlinked" } else { "linked" };
        Ok(map_app_result(
            self.app
                .review()
                .link_tasks(project_scope(&caller), id, other, kind, args.remove)
                .await,
            |_| text_ok(done),
        ))
    }

    /// Short text summary of a task's branch review.
    #[tool(description = "Get a short review summary for a task (branch, files, conflicts)")]
    async fn get_task_review(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetTaskReviewArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let id = task_id(&self.app, caller.project_id, &args.task).await?;
        Ok(map_app_result(
            self.app.review().get(project_scope(&caller), id).await,
            |review| text_ok(format_task_review(&review)),
        ))
    }

    /// Assigns or clears a task assignee.
    #[tool(description = "Assign a task to an agent (or clear assignee)")]
    async fn assign_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AssignTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        let id = task_id(&self.app, caller.project_id, &args.task).await?;
        let assignee = match args
            .agent
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw) => Some(parse_agent_id(raw)?),
            None => None,
        };
        match self
            .app
            .tasks()
            .assign(project_scope(&caller), id, assignee)
            .await
        {
            Ok(task) => Ok(assigned_with_context(
                &self.app,
                &task,
                assignee,
                caller.agent_id,
                project_scope(&caller),
            )
            .await),
            Err(err) => Ok(app_err(&err)),
        }
    }
}

fn cancelled_text(cancelled: &CancelledTask) -> String {
    let mut text = format!("cancelled {}", crate::format::format_task(&cancelled.task));
    if !cancelled.dependents.is_empty() {
        let names: Vec<String> = cancelled
            .dependents
            .iter()
            .map(|task| format!("\"{}\" ({})", task.title().as_str(), task.id()))
            .collect();
        text.push_str("\nThese depend on it and are no longer held back: ");
        text.push_str(&names.join(", "));
    }
    text
}

fn edited_text(edited: &EditedTask) -> String {
    let task = crate::format::format_task(&edited.task);
    if !edited.changed {
        return format!("unchanged {task}");
    }
    let mut text = format!("edited {task}");
    if edited.task.awaits_approval() {
        text.push_str(
            "\nThe handed-in work was made for the old text; send it back if it no longer fits.",
        );
    }
    text
}

async fn assigned_with_context(
    app: &crate::app::McpApp,
    task: &kas_domain::Task,
    assignee: Option<kas_domain::AgentId>,
    from: kas_domain::AgentId,
    scope: kas_app::ProjectScope,
) -> CallToolResult {
    let mut text = format!("assigned {}", crate::format::format_task(task));
    let Some(agent) = assignee else {
        return text_ok(text);
    };
    match app.context().deliver(scope, task.id(), agent, from).await {
        Ok(_) => text_ok(text),
        Err(err) => {
            let note = format!("note: context pack not delivered ({err})");
            text.push('\n');
            text.push_str(&note);
            text_ok(text)
        }
    }
}
