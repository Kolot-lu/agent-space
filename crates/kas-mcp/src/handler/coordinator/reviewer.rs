//! Coordinator `get_review` MCP tool.

use super::reviewer_text::format_review;
use crate::format::{app_err, bad_args, text_err};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{parse_task_id, require_coord_caller};
use crate::tools::args::GetReviewArgs;

#[tool_router(router = coord_reviewer_router, vis = "pub(crate)")]
impl McpHandler {
    /// Latest reviewer record for a task.
    #[tool(description = "Get the latest reviewer findings for a task")]
    async fn get_review(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetReviewArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(reviewer) = self.app.reviewer() else {
            return Ok(text_err("reviewer is not available"));
        };
        let task = parse_task_id(&args.task).map_err(|_| bad_args("invalid task id"))?;
        match reviewer.latest_for_task(task).await {
            Ok(Some(record)) if record.project() == caller.project_id => {
                Ok(crate::format::text_ok(format_review(&record)))
            }
            Ok(_) => Ok(text_err("no review for this task")),
            Err(err) => Ok(app_err(&err)),
        }
    }
}
