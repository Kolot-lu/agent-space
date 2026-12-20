//! Coordinator autonomy MCP tools and the stopped-work guard.

use crate::auth::McpCaller;
use crate::format::{map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::require_coord_caller;
use kas_domain::{AutonomyMode, AutonomyState, ProjectId};

impl McpHandler {
    /// Shared guard: refuse coordinator writes while autonomy is stopped.
    pub(super) async fn refuse_if_autonomy_stopped(
        &self,
        project: ProjectId,
    ) -> Option<CallToolResult> {
        let autonomy = self.app.autonomy()?;
        match autonomy.stopped_reason(project).await {
            Ok(Some(reason)) => Some(text_err(format!(
                "autonomy stopped ({reason}) — ask the user to resume"
            ))),
            Ok(None) => None,
            Err(err) => {
                tracing::warn!(%err, "autonomy stop check failed");
                None
            }
        }
    }

    /// Coordinator caller for a write tool, or the refusal to return.
    pub(super) async fn require_coord_writer(
        &self,
        ctx: &RequestContext<RoleServer>,
    ) -> Result<McpCaller, Box<Result<CallToolResult, McpError>>> {
        let caller = require_coord_caller(ctx, &self.tokens).map_err(|err| Box::new(Err(err)))?;
        if let Some(stopped) = self.refuse_if_autonomy_stopped(caller.project_id).await {
            return Err(Box::new(Ok(stopped)));
        }
        Ok(caller)
    }
}

#[tool_router(router = coord_autonomy_router, vis = "pub(crate)")]
impl McpHandler {
    /// Mode, state, failure limit and budget use for the caller's project.
    #[tool(description = "Get autonomy mode, state, failure limit and budget use")]
    async fn get_autonomy(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(autonomy) = self.app.autonomy() else {
            return Ok(text_err("autonomy is not available"));
        };
        Ok(map_app_result(
            autonomy.get(caller.project_id).await,
            |snap| text_ok(format_autonomy(&snap)),
        ))
    }
}

fn format_autonomy(snap: &kas_app::AutonomySnapshot) -> String {
    let mode = match snap.policy.mode() {
        AutonomyMode::Manual => "manual",
        AutonomyMode::Semi => "semi",
        AutonomyMode::Auto => "auto",
    };
    let state = match &snap.state {
        AutonomyState::Running { .. } => "running".to_owned(),
        AutonomyState::Stopped { reason, .. } => format!("stopped ({})", reason.describe()),
    };
    format!(
        "mode: {mode}\nstate: {state}\nfailure limit: {}\nbudget: tokens {}/{}, minutes {}/{}",
        snap.policy.max_consecutive_failures(),
        snap.tokens_used,
        opt_u64(snap.policy.budget().max_tokens),
        snap.minutes_used,
        opt_u32(snap.policy.budget().max_minutes),
    )
}

fn opt_u64(value: Option<u64>) -> String {
    value.map_or_else(|| "none".to_owned(), |n| n.to_string())
}

fn opt_u32(value: Option<u32>) -> String {
    value.map_or_else(|| "none".to_owned(), |n| n.to_string())
}
