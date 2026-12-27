//! Forge MCP tools: pull-request status and an immediate sync.

use crate::format::{app_err, map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::forge_text::{ForgeNames, format_forge_status};
use crate::handler::tool_prelude::*;
use crate::resolve::require_coord_caller;
use kas_app::{AppResult, ForgeService};
use kas_domain::{ForgeKind, ProjectId, TaskStatus};
use std::collections::HashSet;

#[tool_router(router = coord_forge_router, vis = "pub(crate)")]
impl McpHandler {
    /// Pull requests, issues, CI state and blocked reasons of the caller's project.
    #[tool(
        description = "Show pull requests and issues of the project: state, CI, blocked reason, open fix tasks"
    )]
    async fn get_forge_status(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(forge) = self.app.forge() else {
            return Ok(text_err("forge integration is not available"));
        };
        Ok(map_app_result(
            status_text(self, forge, caller.project_id).await,
            text_ok,
        ))
    }

    /// Runs one forge poll cycle now.
    #[tool(
        description = "Sync pull requests, review threads and CI with the forge now (coordinator only)"
    )]
    async fn sync_forge_now(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(forge) = self.app.forge() else {
            return Ok(text_err("forge integration is not available"));
        };
        match forge.sync_now(caller.project_id).await {
            Ok(()) => Ok(text_ok("forge synced")),
            Err(err) => Ok(app_err(&err)),
        }
    }
}

async fn status_text(
    handler: &McpHandler,
    forge: &ForgeService,
    project: ProjectId,
) -> AppResult<String> {
    let entity = handler.app.projects().get(project).await?;
    let header = match entity.forge().connection() {
        None => "forge: not connected".to_owned(),
        Some(conn) => {
            let kind = match conn.kind() {
                ForgeKind::GitHub => "GitHub",
                ForgeKind::GitLab => "GitLab",
            };
            conn.account().map_or_else(
                || format!("forge: {kind} connected"),
                |account| format!("forge: {kind} connected as {account}"),
            )
        }
    };
    let links = forge.links(project).await?;
    let open_tasks: HashSet<_> = handler
        .app
        .tasks()
        .list(project)
        .await?
        .iter()
        .filter(|task| !matches!(task.status(), TaskStatus::Done | TaskStatus::Cancelled))
        .map(kas_domain::Task::id)
        .collect();
    let repos = entity
        .repos()
        .iter()
        .map(|repo| (repo.id(), repo.name().to_string()))
        .collect();
    Ok(format_forge_status(
        &header,
        &links,
        &ForgeNames { repos, open_tasks },
    ))
}
