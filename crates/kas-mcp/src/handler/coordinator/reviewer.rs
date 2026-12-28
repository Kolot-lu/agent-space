//! Coordinator `get_review` MCP tool.

use super::review_text::TEXT_CHANGED;
use super::reviewer_text::format_review;
use crate::format::{app_err, text_err};
use crate::handler::McpHandler;
use crate::handler::task_ref::task_id;
use crate::handler::tool_prelude::*;
use crate::resolve::{project_scope, require_coord_caller};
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
        let task = task_id(&self.app, caller.project_id, &args.task).await?;
        match reviewer.latest_for_task(task).await {
            Ok(Some(record)) if record.project() == caller.project_id => {
                let mut text = format_review(&record);
                let scope = project_scope(&caller);
                if let Ok(task) = self.app.tasks().get(scope, task).await
                    && task.text_changed_after_hand_in()
                {
                    text.push('\n');
                    text.push_str(TEXT_CHANGED);
                }
                Ok(crate::format::text_ok(text))
            }
            Ok(_) => Ok(text_err("no review for this task")),
            Err(err) => Ok(app_err(&err)),
        }
    }
}
