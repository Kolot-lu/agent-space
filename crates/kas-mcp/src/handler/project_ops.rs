//! Coordinator project mutation tools (undo, rescan, isolation).

use crate::format::{map_app_result, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{parse_isolation_mode, require_coord_caller};
use crate::tools::args::SetProjectIsolationArgs;

#[tool_router(router = project_ops_router, vis = "pub(crate)")]
impl McpHandler {
    /// Undoes the last coordinator identity edit on the caller's project.
    #[tool(description = "Undo the last identity change (name, description or icon)")]
    async fn undo_project_identity(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        Ok(map_app_result(
            self.app
                .projects()
                .undo_identity(caller.project_id, kas_app::EditOrigin::Coordinator)
                .await,
            |project| {
                text_ok(format!(
                    "restored name={} description={}",
                    project.name(),
                    project
                        .description()
                        .map_or("(none)", kas_domain::ProjectDescription::as_str)
                ))
            },
        ))
    }

    /// Re-scans the project folder and returns a short summary.
    #[tool(description = "Rescan this project's folder and return a short summary")]
    async fn rescan_project(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        Ok(crate::handler::project_identity::project_detail_result(
            &self.app,
            self.app.projects().rescan(caller.project_id).await,
        )
        .await)
    }

    /// Sets the project's isolation mode.
    #[tool(description = "Set project isolation mode (in_place or worktrees)")]
    async fn set_project_isolation(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SetProjectIsolationArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let mode = parse_isolation_mode(&args.mode)?;
        Ok(map_app_result(
            self.app
                .projects()
                .set_isolation(caller.project_id, mode)
                .await,
            |project| {
                let label = match project.isolation() {
                    kas_domain::IsolationMode::InPlace => "in_place",
                    kas_domain::IsolationMode::Worktrees => "worktrees",
                };
                text_ok(format!("isolation={label}"))
            },
        ))
    }
}
