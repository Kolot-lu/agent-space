//! Coordinator checkpoint MCP tools.

use super::helpers::{format_checkpoint_diff, format_rollback_outcome, format_task_checkpoints};
use crate::format::{app_err, map_app_result, text_ok};
use crate::handler::McpHandler;
use crate::handler::task_ref::task_id;
use crate::handler::tool_prelude::*;
use crate::resolve::{project_scope, require_coord_caller};
use crate::tools::args::{CheckpointNumberArgs, CheckpointTaskArgs, CreateCheckpointArgs};
use kas_domain::TaskId;

#[tool_router(router = coord_checkpoints_router, vis = "pub(crate)")]
impl McpHandler {
    /// Lists checkpoints for a task (newest first).
    #[tool(description = "List checkpoints for a task (newest first; marks current)")]
    async fn list_checkpoints(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CheckpointTaskArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (scope, id) = coord_task(self, &ctx, &args.task).await?;
        Ok(map_app_result(
            self.app.checkpoints().list(scope, id).await,
            |checkpoints| text_ok(format_task_checkpoints(&checkpoints)),
        ))
    }

    /// Creates a manual checkpoint for a task worktree.
    #[tool(description = "Create a checkpoint snapshot for a task worktree")]
    async fn create_checkpoint(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CreateCheckpointArgs>,
    ) -> Result<CallToolResult, McpError> {
        let opened = coord_task(self, &ctx, &args.task).await?;
        let (scope, id) = opened;
        Ok(map_app_result(
            self.app.checkpoints().create(scope, id, args.label).await,
            |checkpoint| {
                text_ok(format!(
                    "checkpoint #{} “{}” created",
                    checkpoint.number, checkpoint.label
                ))
            },
        ))
    }

    /// Diff of a checkpoint against the current worktree.
    #[tool(description = "Show files changed since a checkpoint (vs current worktree)")]
    async fn get_checkpoint_diff(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CheckpointNumberArgs>,
    ) -> Result<CallToolResult, McpError> {
        match coord_task(self, &ctx, &args.task).await {
            Ok((scope, id)) => Ok(map_app_result(
                self.app.checkpoints().diff(scope, id, args.number).await,
                |files| text_ok(format_checkpoint_diff(&files)),
            )),
            Err(err) => Err(err),
        }
    }

    /// Rolls a task worktree back to a checkpoint.
    #[tool(description = "Roll a task worktree back to a checkpoint (takes a backup first)")]
    async fn rollback_task(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CheckpointNumberArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (scope, id) = coord_task(self, &ctx, &args.task).await?;
        match self
            .app
            .checkpoints()
            .rollback(scope, id, args.number)
            .await
        {
            Ok(outcome) => Ok(text_ok(format_rollback_outcome(&outcome))),
            Err(err) => Ok(app_err(&err)),
        }
    }
}

async fn coord_task(
    handler: &McpHandler,
    ctx: &RequestContext<RoleServer>,
    raw: &str,
) -> Result<(kas_app::ProjectScope, TaskId), McpError> {
    let caller = require_coord_caller(ctx, &handler.tokens)?;
    let id = task_id(&handler.app, caller.project_id, raw).await?;
    Ok((project_scope(&caller), id))
}
