//! Shared helpers for coordinator MCP tools.

use crate::format::{app_err, bad_args, format_agent, format_task, map_app_result, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{
    parse_agent_id, parse_model_choice, parse_reasoning_effort, parse_task_id, require_coord_caller,
};
use crate::tools::args::{AgentRefArgs, SpawnAgentArgs};
use kas_app::{
    AppError, ApproveOutcome, CheckpointTarget, ReviewTarget, RollbackOutcome, TaskCheckpoints,
    TaskReview,
};
use kas_domain::{Agent, AgentKind, ModelChoice, ProjectId, Task, TaskId};

#[derive(Clone, Copy)]
pub(super) enum AgentControl {
    Pause,
    Resume,
    Stop,
}

impl AgentControl {
    pub(super) fn verb(self) -> &'static str {
        match self {
            Self::Pause => "paused",
            Self::Resume => "resumed",
            Self::Stop => "stopped",
        }
    }
}

pub(super) async fn run_agent_control(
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

pub(super) fn format_task_checkpoints(checkpoints: &TaskCheckpoints) -> String {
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

pub(super) fn format_rollback_outcome(outcome: &RollbackOutcome) -> String {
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

pub(super) fn format_task_review(review: &TaskReview) -> String {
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

pub(super) async fn require_project_task(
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
pub(super) async fn with_scoped_task<'a, F, Fut>(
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

pub(super) fn format_checkpoint_diff(files: &[kas_app::FileChange]) -> String {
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
