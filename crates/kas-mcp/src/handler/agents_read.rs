//! Coordinator tools that read agent timelines / messages or set permission mode.

use crate::app::McpApp;
use crate::format::{
    app_err, format_agent, format_agent_event, format_message, map_app_list, map_app_result,
    text_err, text_ok,
};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{
    DEFAULT_LIST_LIMIT, capped_limit, format_permission_mode, parse_agent_id,
    parse_permission_mode, permission_mode_rank, require_coord_caller,
};
use crate::tools::args::{GetAgentOutputArgs, ListMessagesArgs, SetPermissionModeArgs};
use kas_app::AppError;
use kas_domain::{Agent, AgentId, AgentKind, ProjectId};

#[tool_router(router = agents_read_router, vis = "pub(crate)")]
impl McpHandler {
    /// Last N timeline events for a worker (or other non-self agent) as short text lines.
    #[tool(description = "Last N agent timeline events as short text (default 50, max 500)")]
    async fn get_agent_output(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetAgentOutputArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let id = parse_agent_id(&args.agent)?;
        if id == caller.agent_id {
            return Ok(text_err(
                "cannot read the coordinator's own raw stream; pick a worker agent",
            ));
        }
        if let Err(err) = require_project_agent(&self.app, id, caller.project_id).await {
            return Ok(app_err(&err));
        }
        let limit = capped_limit(args.last_n, DEFAULT_LIST_LIMIT);
        let after_seq = match self.app.deps().event_log.last_seq(id).await {
            Ok(Some(last)) => last.saturating_sub(limit as u64),
            Ok(None) => 0,
            Err(err) => return Ok(app_err(&err)),
        };
        Ok(map_app_list(
            self.app.agents().tail_events(id, after_seq, limit).await,
            "(no events)",
            format_agent_event,
        ))
    }

    /// Project mailbox timeline (newest first).
    #[tool(description = "List project mailbox messages (newest first; limit default 50, max 500)")]
    async fn list_messages(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ListMessagesArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let limit = capped_limit(args.limit, DEFAULT_LIST_LIMIT);
        match self
            .app
            .mailbox()
            .list_by_project(caller.project_id, limit)
            .await
        {
            Ok(mut messages) => {
                messages.reverse();
                Ok(map_app_list(Ok(messages), "(no messages)", format_message))
            }
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Sets a worker's permission mode, capped by the coordinator's own mode.
    #[tool(
        description = "Set a worker's permission mode (manual / accept_edits / auto); cannot exceed the coordinator's own mode"
    )]
    async fn set_permission_mode(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SetPermissionModeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let id = parse_agent_id(&args.agent)?;
        let mode = parse_permission_mode(Some(args.mode.as_str()))?;
        let target = match require_project_agent(&self.app, id, caller.project_id).await {
            Ok(agent) => agent,
            Err(err) => return Ok(app_err(&err)),
        };
        if !matches!(target.kind(), AgentKind::Worker) {
            return Ok(text_err(
                "set_permission_mode only applies to worker agents, not the coordinator",
            ));
        }
        let coordinator = match self.app.agents().get(caller.agent_id).await {
            Ok(agent) => agent,
            Err(err) => return Ok(app_err(&err)),
        };
        let cap = coordinator.permission_mode();
        if permission_mode_rank(mode) > permission_mode_rank(cap) {
            return Ok(text_err(format!(
                "permission mode {} is above the coordinator's cap ({})",
                format_permission_mode(mode),
                format_permission_mode(cap)
            )));
        }
        Ok(map_app_result(
            self.app.agents().set_permission_mode(id, mode).await,
            |agent| {
                text_ok(format!(
                    "permission_mode={} for {}",
                    format_permission_mode(agent.permission_mode()),
                    format_agent(&agent)
                ))
            },
        ))
    }
}

/// Loads an agent and ensures it belongs to `project_id` (foreign → not found).
pub(crate) async fn require_project_agent(
    app: &McpApp,
    agent_id: AgentId,
    project_id: ProjectId,
) -> Result<Agent, AppError> {
    let agent = app.agents().get(agent_id).await?;
    if agent.project_id() != project_id {
        return Err(AppError::NotFound {
            entity: "agent",
            id: agent_id.to_string(),
        });
    }
    Ok(agent)
}
