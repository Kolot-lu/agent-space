//! Coordinator-only MCP tools.

use crate::format::{
    app_err, bad_args, format_agent, format_permission, format_task, map_app_list, map_app_result,
    text_err, text_ok,
};
use crate::handler::McpHandler;
use crate::handler::agents_read::require_project_agent;
use crate::handler::project_identity::build_update_patch;
use crate::handler::tool_prelude::*;
use crate::resolve::{
    parse_agent_id, parse_agent_kind, parse_agent_name, parse_model_choice, parse_permission_mode,
    parse_reasoning_effort, parse_role_name, parse_task_command, parse_task_id, parse_task_title,
    require_coord_agent, require_coord_caller,
};
use crate::tools::args::{
    AgentRefArgs, AnswerPermissionArgs, AssignTaskArgs, CheckpointNumberArgs, CheckpointTaskArgs,
    CreateCheckpointArgs, CreateTaskArgs, GetTaskReviewArgs, SendInputArgs, SpawnAgentArgs,
    UpdateProjectArgs, UpdateTaskArgs,
};
use kas_app::{
    AppError, ApproveOutcome, CheckpointTarget, EditOrigin, ReviewTarget, RollbackOutcome,
    TaskCheckpoints, TaskReview,
};
use kas_domain::{
    Agent, AgentKind, Answerer, ModelChoice, ProjectId, Task, TaskCommand, TaskId, TaskSpec,
};
use std::str::FromStr;

#[tool_router(router = coordinator_router, vis = "pub(crate)")]
impl McpHandler {
    /// Spawns an agent in the caller's project.
    #[tool(
        description = "Spawn an agent (name, role, provider?, model?, reasoning_effort?, permissions?). Omit model to use settings defaults."
    )]
    async fn spawn_agent(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SpawnAgentArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let name = parse_agent_name(&args.name)?;
        let role = parse_role_name(&args.role)?;
        let permission_mode = parse_permission_mode(args.permissions.as_deref())?;
        let kind = parse_agent_kind(args.kind.as_deref())?;
        let model = resolve_spawn_model(&self.app, caller.project_id, &role, kind, &args)?;
        match self
            .app
            .agents()
            .spawn(caller.project_id, name, role, kind, model, permission_mode)
            .await
        {
            Ok(agent) => {
                // A failed last-used write must not fail the spawn (kas-mcp has no tracing).
                let _ = self
                    .app
                    .settings()
                    .record_last_used(caller.project_id, agent.model().clone())
                    .await;
                Ok(text_ok(format!("spawned {}", format_agent(&agent))))
            }
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Sends prompt text to a live agent session.
    #[tool(description = "Send input text to an agent")]
    async fn send_input(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SendInputArgs>,
    ) -> Result<CallToolResult, McpError> {
        let _caller = require_coord_caller(&ctx, &self.tokens)?;
        let id = parse_agent_id(&args.agent)?;
        Ok(map_app_result(
            self.app.agents().send_input(id, args.text).await,
            |()| text_ok(format!("input sent to {id}")),
        ))
    }

    /// Pauses an agent.
    #[tool(description = "Pause an agent")]
    async fn pause_agent(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AgentRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        run_agent_control(self, &ctx, &args, AgentControl::Pause).await
    }

    /// Resumes a paused agent.
    #[tool(description = "Resume a paused agent")]
    async fn resume_agent(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(AgentRefArgs { agent }): Parameters<AgentRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        let args = AgentRefArgs { agent };
        run_agent_control(self, &ctx, &args, AgentControl::Resume).await
    }

    /// Resumes a waiting-limit agent immediately instead of waiting for the timer.
    #[tool(description = "Resume a waiting-limit agent now (skip the timer)")]
    async fn resume_agent_now(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AgentRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, id) = require_coord_agent(&ctx, &self.tokens, &args.agent)?;
        if let Err(err) = require_project_agent(&self.app, id, caller.project_id).await {
            return Ok(app_err(&err));
        }
        Ok(map_formatted_agent(
            "resumed now",
            self.app.limits().resume_now(id).await,
        ))
    }

    /// Stops an agent.
    #[tool(description = "Stop an agent")]
    async fn stop_agent(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AgentRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        let control = AgentControl::Stop;
        run_agent_control(self, &ctx, &args, control).await
    }

    /// Creates a task in the project.
    #[tool(description = "Create a task (title, role, description?)")]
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
        Ok(map_formatted_task(
            "created",
            self.app
                .tasks()
                .create(caller.project_id, title, spec, role)
                .await,
        ))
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

    /// Lists checkpoints for a task (newest first).
    #[tool(description = "List checkpoints for a task (newest first; marks current)")]
    async fn list_checkpoints(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CheckpointTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        with_scoped_task(self, &ctx, &args.task, |id| async move {
            map_app_result(self.app.checkpoints().list(id).await, |checkpoints| {
                text_ok(format_task_checkpoints(&checkpoints))
            })
        })
        .await
    }

    /// Creates a manual checkpoint for a task worktree.
    #[tool(description = "Create a checkpoint snapshot for a task worktree")]
    async fn create_checkpoint(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CreateCheckpointArgs>,
    ) -> Result<CallToolResult, McpError> {
        with_scoped_task(self, &ctx, &args.task, |id| async move {
            map_app_result(
                self.app.checkpoints().create(id, args.label).await,
                |checkpoint| {
                    text_ok(format!(
                        "checkpoint #{} “{}” created",
                        checkpoint.number, checkpoint.label
                    ))
                },
            )
        })
        .await
    }

    /// Diff of a checkpoint against the current worktree.
    #[tool(description = "Show files changed since a checkpoint (vs current worktree)")]
    async fn get_checkpoint_diff(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CheckpointNumberArgs>,
    ) -> Result<CallToolResult, McpError> {
        with_scoped_task(self, &ctx, &args.task, |id| async move {
            map_app_result(
                self.app.checkpoints().diff(id, args.number).await,
                |files| text_ok(format_checkpoint_diff(&files)),
            )
        })
        .await
    }

    /// Rolls a task worktree back to a checkpoint.
    #[tool(description = "Roll a task worktree back to a checkpoint (takes a backup first)")]
    async fn rollback_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CheckpointNumberArgs>,
    ) -> Result<CallToolResult, McpError> {
        with_scoped_task(self, &ctx, &args.task, |id| async move {
            match self.app.checkpoints().rollback(id, args.number).await {
                Ok(outcome) => text_ok(format_rollback_outcome(&outcome)),
                Err(err) => app_err(&err),
            }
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
        let _caller = require_coord_caller(&ctx, &self.tokens)?;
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
        Ok(map_formatted_task(
            "assigned",
            self.app.tasks().assign(id, assignee).await,
        ))
    }

    /// Lists pending permission requests for agents in the project.
    #[tool(description = "List pending permission requests in the project")]
    async fn list_permission_requests(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let agents = match self.app.agents().list(caller.project_id).await {
            Ok(agents) => agents,
            Err(err) => return Ok(app_err(&err)),
        };
        let ids: Vec<_> = agents.iter().map(kas_domain::Agent::id).collect();
        Ok(map_app_list(
            self.app.deps().permissions.list_pending(&ids).await,
            "(no pending permissions)",
            format_permission,
        ))
    }

    /// Answers a pending permission request.
    #[tool(description = "Answer a permission request (id, choice)")]
    async fn answer_permission(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AnswerPermissionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let _caller = require_coord_caller(&ctx, &self.tokens)?;
        let id = kas_domain::PermissionRequestId::from_str(args.id.trim()).map_err(|_| {
            McpError::invalid_params(format!("invalid permission id: {}", args.id), None)
        })?;
        Ok(map_app_result(
            self.app
                .agents()
                .answer_permission(id, args.choice, Answerer::Coordinator)
                .await,
            |request| text_ok(format!("answered {}", format_permission(&request))),
        ))
    }

    /// Reads the caller's project identity fields.
    #[tool(
        description = "Get this project's name, description, icon, root, repos, isolation and coordinator edit switch"
    )]
    async fn get_project(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        Ok(crate::handler::project_identity::project_detail_result(
            &self.app,
            self.app.projects().get(caller.project_id).await,
        )
        .await)
    }

    /// Updates the caller's project name, description or emoji icon. The user can undo this change.
    #[tool(
        description = "Update this project's name, description or emoji icon. The user can undo the change."
    )]
    async fn update_project(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<UpdateProjectArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let patch = match build_update_patch(&args) {
            Ok(patch) => patch,
            Err(err) => return Ok(text_err(err)),
        };
        Ok(map_app_result(
            self.app
                .projects()
                .update(caller.project_id, patch, EditOrigin::Coordinator)
                .await,
            |project| text_ok(format!("updated name={} (user can undo)", project.name())),
        ))
    }
}

#[derive(Clone, Copy)]
enum AgentControl {
    Pause,
    Resume,
    Stop,
}

impl AgentControl {
    fn verb(self) -> &'static str {
        match self {
            Self::Pause => "paused",
            Self::Resume => "resumed",
            Self::Stop => "stopped",
        }
    }
}

async fn run_agent_control(
    handler: &McpHandler,
    ctx: &RequestContext<RoleServer>,
    args: &AgentRefArgs,
    control: AgentControl,
) -> Result<CallToolResult, McpError> {
    let _caller = require_coord_caller(ctx, &handler.tokens)?;
    let id = parse_agent_id(&args.agent)?;
    let result = match control {
        AgentControl::Pause => handler.app.agents().pause(id).await,
        AgentControl::Resume => handler.app.agents().resume(id).await,
        AgentControl::Stop => handler.app.agents().stop(id).await,
    };
    Ok(map_formatted_agent(control.verb(), result))
}

fn map_formatted_agent(verb: &str, result: Result<Agent, AppError>) -> CallToolResult {
    map_app_result(result, |agent| {
        text_ok(format!("{verb} {}", format_agent(&agent)))
    })
}

fn map_formatted_task(verb: &str, result: Result<Task, AppError>) -> CallToolResult {
    map_app_result(result, |task| {
        text_ok(format!("{verb} {}", format_task(&task)))
    })
}

fn map_approve_outcome(result: Result<ApproveOutcome, AppError>) -> CallToolResult {
    map_app_result(result, |outcome| text_ok(format_approve_outcome(&outcome)))
}

fn format_approve_outcome(outcome: &ApproveOutcome) -> String {
    match outcome {
        ApproveOutcome::Done {
            merge: Some(commit),
        } => {
            let short: String = commit.chars().take(7).collect();
            format!("approved and merged ({short})")
        }
        ApproveOutcome::Done { merge: None } => "approved".into(),
        ApproveOutcome::Conflicts { files } => {
            format!("conflicts in {} file(s): {}", files.len(), files.join(", "))
        }
        ApproveOutcome::TargetDirty { files } => format!(
            "target branch dirty ({} path(s)): {}",
            files.len(),
            files.join(", ")
        ),
    }
}

fn format_task_checkpoints(checkpoints: &TaskCheckpoints) -> String {
    match &checkpoints.target {
        CheckpointTarget::NoAssignee => {
            "checkpoints need an agent working in its own worktree (no assignee)".into()
        }
        CheckpointTarget::InPlace => {
            "checkpoints need an agent working in its own worktree (in-place agent)".into()
        }
        CheckpointTarget::Worktree { list } if list.items.is_empty() => {
            "No checkpoints yet. One is saved when work starts, when the task is sent for review and when it is sent back.".into()
        }
        CheckpointTarget::Worktree { list } => {
            let current = list.current;
            list.items
                .iter()
                .map(|item| {
                    let marker = if current == Some(item.number) {
                        " (current)"
                    } else {
                        ""
                    };
                    format!(
                        "#{} {} · {} · {} files +{} −{}{marker}",
                        item.number,
                        item.label,
                        item.created_at,
                        item.files,
                        item.added,
                        item.removed
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
    }
}

fn format_rollback_outcome(outcome: &RollbackOutcome) -> String {
    let paused = if outcome.paused_agent {
        "agent paused"
    } else {
        "agent not paused"
    };
    format!(
        "rolled back; backup “{}” (#{}); {paused}",
        outcome.backup.label, outcome.backup.number
    )
}

fn format_task_review(review: &TaskReview) -> String {
    match &review.target {
        ReviewTarget::NoAssignee => format!(
            "{}: no assignee (approve marks done only)",
            review.task.title()
        ),
        ReviewTarget::InPlace => format!(
            "{}: in-place agent (approve marks done only)",
            review.task.title()
        ),
        ReviewTarget::Worktree {
            repo_name,
            review: branch,
            ..
        } => {
            let (added, removed) = branch.files.iter().fold((0u32, 0u32), |acc, file| {
                (
                    acc.0.saturating_add(file.added),
                    acc.1.saturating_add(file.removed),
                )
            });
            let conflicts = if branch.conflicts.is_empty() {
                "no conflicts".to_owned()
            } else {
                format!("conflicts in {}", branch.conflicts.join(", "))
            };
            format!(
                "{}: {} → {} ({}), {} files +{added} −{removed}, {} uncommitted, {conflicts}",
                review.task.title(),
                branch.branch,
                branch.target,
                repo_name,
                branch.files.len(),
                branch.uncommitted_files
            )
        }
    }
}

async fn require_project_task(
    app: &crate::app::McpApp,
    task_id: TaskId,
    project_id: ProjectId,
) -> Result<Task, AppError> {
    let task = app.tasks().get(task_id).await?;
    if task.project_id() != project_id {
        return Err(AppError::NotFound {
            entity: "task",
            id: task_id.to_string(),
        });
    }
    Ok(task)
}

/// Parses `task`, scopes it to the caller's project, then runs `run`.
async fn with_scoped_task<'a, F, Fut>(
    handler: &'a McpHandler,
    ctx: &RequestContext<RoleServer>,
    task: &str,
    run: F,
) -> Result<CallToolResult, McpError>
where
    F: FnOnce(TaskId) -> Fut,
    Fut: std::future::Future<Output = CallToolResult> + 'a,
{
    let caller = require_coord_caller(ctx, &handler.tokens)?;
    let id = parse_task_id(task)?;
    if let Err(err) = require_project_task(&handler.app, id, caller.project_id).await {
        return Ok(app_err(&err));
    }
    Ok(run(id).await)
}

fn format_checkpoint_diff(files: &[kas_app::FileChange]) -> String {
    if files.is_empty() {
        return "(no changes)".into();
    }
    files
        .iter()
        .map(|f| {
            if f.binary {
                format!("{} (binary)", f.path)
            } else {
                format!("{} +{} −{}", f.path, f.added, f.removed)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn resolve_spawn_model(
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
