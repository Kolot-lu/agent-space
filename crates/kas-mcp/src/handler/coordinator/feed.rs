//! Coordinator project-feed MCP tools.

use crate::format::{map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::require_coord_caller;
use crate::tools::args::PostStatusArgs;

#[tool_router(router = coord_feed_router, vis = "pub(crate)")]
impl McpHandler {
    /// Posts a short status line to the project feed.
    #[tool(description = "Post a short status line to the project feed")]
    async fn post_status(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<PostStatusArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(reports) = self.app.reports() else {
            return Ok(text_err("reports are not available"));
        };
        Ok(map_app_result(
            reports
                .post_status(caller.project_id, caller.agent_id, args.text)
                .await,
            |_| text_ok("posted"),
        ))
    }
}
