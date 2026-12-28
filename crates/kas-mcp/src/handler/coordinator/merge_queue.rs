//! Merge-queue MCP tools.

use crate::format::{app_err, map_app_result, text_ok};
use crate::handler::McpHandler;
use crate::handler::task_ref::task_id;
use crate::handler::tool_prelude::*;
use crate::resolve::{caller_from_ctx, require_coord_caller};
use crate::tools::args::{CancelMergeArgs, RetryMergeArgs, SetMergeChecksArgs};
use kas_domain::{AgentId, MergeCheck, MergeEntry, MergeEntryId, RepoId, TaskId};

use kas_app::AppError;

use super::merge_queue_text::{format_entry, format_merge_queue};

#[tool_router(router = merge_queue_router, vis = "pub(crate)")]
impl McpHandler {
    /// Lists merge-queue entries for the caller's project.
    #[tool(description = "List merge-queue entries (workers see only their own tasks)")]
    async fn get_merge_queue(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let listed = self.app.merge_queue().list(caller.project_id).await;
        let entries = match listed {
            Ok(entries) => entries,
            Err(err) => return Ok(app_err(&err)),
        };
        let visible = visible_entries(self, &caller, entries).await;
        Ok(map_app_result(visible, |rows| {
            text_ok(format_merge_queue(&rows))
        }))
    }
}

#[tool_router(router = coord_merge_queue_router, vis = "pub(crate)")]
impl McpHandler {
    /// Cancels a task's active and blocked merge-queue entries.
    #[tool(description = "Cancel a task's merge-queue entries (coordinator only)")]
    async fn cancel_merge(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CancelMergeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let task = task_id(&self.app, caller.project_id, &args.task).await?;
        if let Err(err) = own_task(self, caller.project_id, task).await {
            return Ok(app_err(&err));
        }
        Ok(map_app_result(
            self.app.merge_queue().cancel_task(task).await,
            |changed| text_ok(cancel_text(&changed)),
        ))
    }

    /// Retries a blocked merge-queue entry.
    #[tool(description = "Retry a blocked merge-queue entry (coordinator only)")]
    async fn retry_merge(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<RetryMergeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let id = parse_entry_id(&args.entry)?;
        if let Err(err) = own_entry(self, caller.project_id, id).await {
            return Ok(app_err(&err));
        }
        match self.app.merge_queue().retry(id).await {
            Ok(entry) => {
                let listed = match self.app.merge_queue().list(caller.project_id).await {
                    Ok(rows) => rows,
                    Err(_) => vec![entry.clone()],
                };
                Ok(text_ok(format!(
                    "retried {}",
                    format_entry(&entry, &listed)
                )))
            }
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Replaces a repository's merge checks.
    #[tool(description = "Set a repository's merge checks (coordinator only)")]
    async fn set_merge_checks(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SetMergeChecksArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let repo = parse_repo_id(&args.repo)?;
        let checks = match parse_checks(&args.checks) {
            Ok(checks) => checks,
            Err(err) => return Ok(app_err(&err)),
        };
        Ok(map_app_result(
            self.app
                .merge_queue()
                .set_checks(caller.project_id, repo, checks)
                .await,
            |updated| {
                text_ok(format!(
                    "set {} merge check(s) on {}",
                    updated.merge_checks().len(),
                    updated.name()
                ))
            },
        ))
    }
}

async fn visible_entries(
    handler: &McpHandler,
    caller: &crate::auth::McpCaller,
    entries: Vec<MergeEntry>,
) -> Result<Vec<MergeEntry>, AppError> {
    if caller.toolset == crate::auth::ToolsetKind::Coordinator {
        return Ok(entries);
    }
    let mut kept = Vec::new();
    for entry in entries {
        if task_assigned_to(handler, entry.task(), caller.agent_id).await? {
            kept.push(entry);
        }
    }
    Ok(kept)
}

async fn task_assigned_to(
    handler: &McpHandler,
    task: TaskId,
    agent: AgentId,
) -> Result<bool, AppError> {
    let loaded = handler.app.deps().tasks.get(task).await?;
    Ok(loaded.is_some_and(|task| task.assignee() == Some(agent)))
}

async fn own_task(
    handler: &McpHandler,
    project: kas_domain::ProjectId,
    task: TaskId,
) -> Result<(), AppError> {
    let loaded = handler
        .app
        .tasks()
        .get(kas_app::ProjectScope::Project(project), task)
        .await?;
    if loaded.project_id() != project {
        return Err(AppError::NotFound {
            entity: "task",
            id: task.to_string(),
        });
    }
    Ok(())
}

async fn own_entry(
    handler: &McpHandler,
    project: kas_domain::ProjectId,
    id: MergeEntryId,
) -> Result<(), AppError> {
    let listed = handler.app.merge_queue().list(project).await?;
    if listed.iter().any(|entry| entry.id() == id) {
        Ok(())
    } else {
        Err(AppError::NotFound {
            entity: "merge_entry",
            id: id.to_string(),
        })
    }
}

fn parse_entry_id(raw: &str) -> Result<MergeEntryId, McpError> {
    raw.parse()
        .map_err(|_| McpError::invalid_params(format!("invalid merge entry id `{raw}`"), None))
}

fn parse_repo_id(raw: &str) -> Result<RepoId, McpError> {
    raw.parse()
        .map_err(|_| McpError::invalid_params(format!("invalid repo id `{raw}`"), None))
}

fn parse_checks(checks: &[crate::tools::args::MergeCheckArg]) -> Result<Vec<MergeCheck>, AppError> {
    checks
        .iter()
        .map(|check| {
            MergeCheck::new(check.name.clone(), check.argv.clone()).map_err(AppError::Domain)
        })
        .collect()
}

fn cancel_text(changed: &[MergeEntry]) -> String {
    if changed.is_empty() {
        return "no merge-queue entries to cancel".into();
    }
    format!("cancelled {} merge-queue entries", changed.len())
}
