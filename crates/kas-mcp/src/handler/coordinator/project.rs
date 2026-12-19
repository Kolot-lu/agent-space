//! Coordinator project identity MCP tools.

use crate::format::{map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::project_identity::build_update_patch;
use crate::handler::tool_prelude::*;
use crate::resolve::require_coord_caller;
use crate::tools::args::UpdateProjectArgs;
use kas_app::EditOrigin;

#[tool_router(router = coord_project_router, vis = "pub(crate)")]
impl McpHandler {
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
