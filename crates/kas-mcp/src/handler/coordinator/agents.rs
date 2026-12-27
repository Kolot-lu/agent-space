//! Coordinator agent lifecycle MCP tools.

use super::helpers::{AgentControl, map_formatted_agent, resolve_spawn_model, run_agent_control};
use crate::format::{app_err, format_agent, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{
    parse_agent_kind, parse_agent_name, parse_permission_mode, parse_role_name, project_scope,
    require_coord_agent,
};
use crate::tools::args::{AgentRefArgs, SendInputArgs, SpawnAgentArgs};

#[tool_router(router = coord_agents_router, vis = "pub(crate)")]
impl McpHandler {
    /// Spawns an agent in the caller's project.
    #[tool(
        description = "Spawn an agent (name, role, provider?, model?, reasoning_effort?, permissions?). Omit model to use settings defaults."
    )]
    async fn spawn_agent(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SpawnAgentArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        let name = parse_agent_name(&args.name)?;
        let role = parse_role_name(&args.role)?;
        let permission_mode = parse_permission_mode(args.permissions.as_deref())?;
        let kind = parse_agent_kind(args.kind.as_deref())?;
        let model = resolve_spawn_model(&self.app, caller.project_id, &role, kind, &args)?;
        match self
            .app
            .agents()
            .spawn(caller.project_id, name, role, kind, model, permission_mode)
            .await
        {
            Ok(agent) => {
                // A failed last-used write must not fail the spawn (kas-mcp has no tracing).
                let _ = self
                    .app
                    .settings()
                    .record_last_used(caller.project_id, agent.model().clone())
                    .await;
                Ok(text_ok(spawned_text(&self.app, &agent)))
            }
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Sends prompt text to a live agent session.
    #[tool(description = "Send input text to an agent")]
    async fn send_input(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SendInputArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        let id = crate::resolve::parse_agent_id(&args.agent)?;
        Ok(crate::format::map_app_result(
            self.app
                .agents()
                .send_or_queue(project_scope(&caller), id, args.text)
                .await,
            |delivery| match delivery {
                kas_app::PromptDelivery::Sent => text_ok(format!("input sent to {id}")),
                kas_app::PromptDelivery::Queued { position } => text_ok(format!(
                    "queued (#{position}): {id} wakes when a session slot frees"
                )),
                kas_app::PromptDelivery::Steered => {
                    text_ok(format!("input sent into {id}'s running turn"))
                }
                kas_app::PromptDelivery::QueuedForTurn { position, .. } => text_ok(format!(
                    "queued (#{position}): {id} is working; it gets the input when its turn ends"
                )),
            },
        ))
    }

    /// Pauses an agent.
    #[tool(description = "Pause an agent")]
    async fn pause_agent(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AgentRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        run_agent_control(self, &ctx, &args, AgentControl::Pause).await
    }

    /// Resumes a paused agent or starts a stopped or failed one.
    #[tool(
        description = "Resume a paused agent, or start a stopped or failed one again (it keeps its session and gets its waiting mail)"
    )]
    async fn resume_agent(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(AgentRefArgs { agent }): Parameters<AgentRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        // A start spends budget: refused while autonomy is stopped, like a spawn.
        coord_writer!(self, ctx);
        let args = AgentRefArgs { agent };
        run_agent_control(self, &ctx, &args, AgentControl::Resume).await
    }

    /// Resumes a waiting-limit agent immediately instead of waiting for the timer.
    #[tool(description = "Resume a waiting-limit agent now (skip the timer)")]
    async fn resume_agent_now(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AgentRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, id) = require_coord_agent(&ctx, &self.tokens, &args.agent)?;
        Ok(map_formatted_agent(
            "resumed now",
            self.app
                .limits()
                .resume_now(project_scope(&caller), id)
                .await,
        ))
    }

    /// Stops an agent.
    #[tool(description = "Stop an agent")]
    async fn stop_agent(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AgentRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        let control = AgentControl::Stop;
        run_agent_control(self, &ctx, &args, control).await
    }

    /// Closes an idle agent's session; it keeps its history and wakes on the next message.
    #[tool(
        description = "Close an idle agent's session to free memory; it keeps its history and wakes on the next message"
    )]
    async fn sleep_agent(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(target): Parameters<AgentRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        run_agent_control(self, &ctx, &target, AgentControl::Sleep).await
    }
}

/// Spawn result; a spawn that waits for a session slot says so.
fn spawned_text(app: &crate::app::McpApp, agent: &kas_domain::Agent) -> String {
    let spawned = format!("spawned {}", format_agent(agent));
    if !matches!(agent.status(), kas_domain::AgentStatus::Created) {
        return spawned;
    }
    let (live, cap, _) = app.agents().slots_snapshot();
    format!("{spawned}\nqueued: {live}/{cap} live sessions; starts when a slot frees")
}
