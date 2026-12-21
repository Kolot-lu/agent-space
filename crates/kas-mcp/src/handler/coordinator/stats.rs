//! Coordinator `get_model_stats` MCP tool.

use super::stats_text::format_model_stats;
use crate::format::{bad_args, text_err};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{project_scope, require_coord_caller};
use kas_domain::{RoleName, StatsWindow};
use schemars::JsonSchema;
use serde::Deserialize;

/// `get_model_stats` arguments.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub(crate) struct GetModelStatsArgs {
    /// Restrict rows and hints to one role.
    #[serde(default)]
    pub role: Option<String>,
    /// Window: `last7_days`, `last30_days`, `all`. Default `last30_days`.
    #[serde(default)]
    pub window: Option<String>,
}

#[tool_router(router = coord_stats_router, vis = "pub(crate)")]
impl McpHandler {
    /// This project's model stats and switch hints, tokens only.
    #[tool(description = "Get this project's model stats and token-per-task hints")]
    async fn get_model_stats(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetModelStatsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(stats) = self.app.stats() else {
            return Ok(text_err("model stats are not available"));
        };
        let window = parse_window(args.window.as_deref())?;
        let role = parse_role(args.role.as_deref())?;
        match stats
            .model_stats(project_scope(&caller), Some(caller.project_id), window)
            .await
        {
            Err(err) => Ok(crate::format::app_err(&err)),
            Ok(model) => Ok(crate::format::text_ok(format_model_stats(
                &model,
                role.as_ref(),
            ))),
        }
    }
}

fn parse_window(raw: Option<&str>) -> Result<StatsWindow, McpError> {
    match raw.unwrap_or("last30_days") {
        "last7_days" => Ok(StatsWindow::Last7Days),
        "last30_days" => Ok(StatsWindow::Last30Days),
        "all" => Ok(StatsWindow::All),
        other => Err(bad_args(format!("unknown window `{other}`"))),
    }
}

fn parse_role(raw: Option<&str>) -> Result<Option<RoleName>, McpError> {
    match raw {
        None => Ok(None),
        Some(name) => RoleName::new(name)
            .map(Some)
            .map_err(|err| bad_args(err.to_string())),
    }
}
