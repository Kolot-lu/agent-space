//! Coordinator overlap MCP tool.

use crate::format::{map_app_result, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::require_coord_caller;
use kas_app::Overlap;

#[tool_router(router = coord_overlaps_router, vis = "pub(crate)")]
impl McpHandler {
    /// Lists current overlapping active-task pairs.
    #[tool(description = "List overlapping active tasks and the shared paths")]
    async fn get_overlaps(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let listed = self.app.overlap().overlaps(caller.project_id).await;
        Ok(map_app_result(listed, |overlaps| {
            text_ok(format_overlaps(&overlaps))
        }))
    }
}

fn format_overlaps(overlaps: &[Overlap]) -> String {
    if overlaps.is_empty() {
        return "no overlaps".into();
    }
    overlaps
        .iter()
        .map(|item| {
            format!(
                "{} / {}: {}",
                item.title_a,
                item.title_b,
                item.paths.join(", ")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
