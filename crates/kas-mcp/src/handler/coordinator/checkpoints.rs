//! Coordinator checkpoint MCP tools.

use super::helpers::{
    format_checkpoint_diff, format_rollback_outcome, format_task_checkpoints, with_scoped_task,
};
use crate::format::{app_err, map_app_result, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::tools::args::{CheckpointNumberArgs, CheckpointTaskArgs, CreateCheckpointArgs};

#[tool_router(router = coord_checkpoints_router, vis = "pub(crate)")]
impl McpHandler {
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
}
