//! Coordinator tools that read agent timelines / messages or set permission mode.

use crate::app::McpApp;
use crate::format::{
    app_err, format_agent, format_agent_activity, format_agent_event, format_message, map_app_list,
    map_app_result, text_err, text_ok,
};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{
    DEFAULT_LIST_LIMIT, capped_limit, format_permission_mode, parse_permission_mode,
    permission_mode_rank, require_coord_agent, require_coord_caller,
};
use crate::tools::args::{
    AgentRefArgs, GetAgentOutputArgs, ListMessagesArgs, SetPermissionModeArgs,
};
use kas_app::AppError;
use kas_domain::{Agent, AgentId, AgentKind, AgentName, ProjectId};
use std::str::FromStr;

#[tool_router(router = agents_read_router, vis = "pub(crate)")]
impl McpHandler {
    /// Last N timeline events for a worker (or other non-self agent) as short text lines.
    #[tool(description = "Last N agent timeline events as short text (default 50, max 500)")]
    async fn get_agent_output(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetAgentOutputArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (caller, id) = require_coord_agent(&ctx, &self.tokens, &args.agent)?;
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

    /// Short snapshot of what an agent is doing right now.
    #[tool(
        description = "Current agent activity: status, waiting-on, task, turn, last tool calls, running commands"
    )]
    async fn get_agent_activity(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AgentRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let agent = match resolve_project_agent(&self.app, caller.project_id, &args.agent).await {
            Ok(agent) => agent,
            Err(err) => return Ok(app_err(&err)),
        };
        let activity = match self
            .app
            .agents()
            .activity(agent.id(), self.app.commands())
            .await
        {
            Ok(activity) => activity,
            Err(err) => return Ok(app_err(&err)),
        };
        let last_report = match self.app.reports() {
            Some(reports) => match reports.last_for_agent(agent.id()).await {
                Ok(report) => report,
                Err(err) => return Ok(app_err(&err)),
            },
            None => None,
        };
        let mut text =
            format_agent_activity(&activity, last_report.as_ref(), self.app.local_offset());
        if let Some(line) = crate::handler::question_fmt::waiting_for_agent(
            &self.app,
            caller.project_id,
            agent.id(),
        )
        .await
        {
            text.push('\n');
            text.push_str(&line);
        }
        Ok(text_ok(text))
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
        let (caller, id) = require_coord_agent(&ctx, &self.tokens, &args.agent)?;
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

/// Resolves a coordinator agent argument as uuid or project-local name.
async fn resolve_project_agent(
    app: &McpApp,
    project_id: ProjectId,
    raw: &str,
) -> Result<Agent, AppError> {
    let trimmed = raw.trim();
    if let Ok(id) = AgentId::from_str(trimmed) {
        return require_project_agent(app, id, project_id).await;
    }
    let name = AgentName::new(trimmed).map_err(|_| AppError::NotFound {
        entity: "agent",
        id: trimmed.to_owned(),
    })?;
    app.deps()
        .agents
        .find_by_name(project_id, &name)
        .await?
        .ok_or(AppError::NotFound {
            entity: "agent",
            id: trimmed.to_owned(),
        })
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
