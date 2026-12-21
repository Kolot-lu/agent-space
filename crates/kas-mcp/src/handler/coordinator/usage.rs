//! Coordinator `get_usage` MCP tool.

use super::usage_text::format_usage;
use crate::format::{bad_args, text_err};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{project_scope, require_coord_caller};
use kas_domain::{UsageGroup, UsageWindow};
use schemars::JsonSchema;
use serde::Deserialize;

/// `get_usage` arguments.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub(crate) struct GetUsageArgs {
    /// Window: `today`, `last_7_days`, `this_week`, `this_month`, `all`. Default `today`.
    #[serde(default)]
    pub window: Option<String>,
    /// Group: `project`, `role`, `agent`, `task`, `model`. Default `role`.
    #[serde(default)]
    pub group: Option<String>,
}

#[tool_router(router = coord_usage_router, vis = "pub(crate)")]
impl McpHandler {
    /// This project's token summary and standing-budget statuses.
    #[tool(description = "Get this project's token usage summary and budget statuses")]
    async fn get_usage(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetUsageArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(usage) = self.app.usage() else {
            return Ok(text_err("usage is not available"));
        };
        let window = parse_window(args.window.as_deref())?;
        let group = parse_group(args.group.as_deref())?;
        let scope = project_scope(&caller);
        let summary = usage
            .summary(scope, Some(caller.project_id), window, group)
            .await;
        let budgets = usage.budgets(scope, Some(caller.project_id)).await;
        match summary {
            Err(err) => Ok(crate::format::app_err(&err)),
            Ok(summary) => match budgets {
                Err(err) => Ok(crate::format::app_err(&err)),
                Ok(budgets) => Ok(crate::format::text_ok(format_usage(
                    &summary, &budgets, window, group,
                ))),
            },
        }
    }
}

fn parse_window(raw: Option<&str>) -> Result<UsageWindow, McpError> {
    match raw.unwrap_or("today") {
        "today" => Ok(UsageWindow::Today),
        "last_7_days" => Ok(UsageWindow::Last7Days),
        "this_week" => Ok(UsageWindow::ThisWeek),
        "this_month" => Ok(UsageWindow::ThisMonth),
        "all" => Ok(UsageWindow::All),
        other => Err(bad_args(format!("unknown window `{other}`"))),
    }
}

fn parse_group(raw: Option<&str>) -> Result<UsageGroup, McpError> {
    match raw.unwrap_or("role") {
        "project" => Ok(UsageGroup::Project),
        "role" => Ok(UsageGroup::Role),
        "agent" => Ok(UsageGroup::Agent),
        "task" => Ok(UsageGroup::Task),
        "model" => Ok(UsageGroup::Model),
        other => Err(bad_args(format!("unknown group `{other}`"))),
    }
}
