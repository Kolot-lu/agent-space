//! Coordinator permission MCP tools.

use crate::format::{format_permission, map_app_list, map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{project_scope, require_coord_caller};
use crate::tools::args::AnswerPermissionArgs;
use kas_domain::Answerer;
use std::str::FromStr;

#[tool_router(router = coord_permissions_router, vis = "pub(crate)")]
impl McpHandler {
    /// Lists pending permission requests for agents in the project.
    #[tool(description = "List pending permission requests in the project")]
    async fn list_permission_requests(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let agents = match self.app.agents().list(caller.project_id).await {
            Ok(agents) => agents,
            Err(err) => return Ok(crate::format::app_err(&err)),
        };
        let ids: Vec<_> = agents.iter().map(kas_domain::Agent::id).collect();
        Ok(map_app_list(
            self.app.deps().permissions.list_pending(&ids).await,
            "(no pending permissions)",
            format_permission,
        ))
    }

    /// Answers a pending permission request.
    #[tool(description = "Answer a permission request (id, choice)")]
    async fn answer_permission(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AnswerPermissionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let id = kas_domain::PermissionRequestId::from_str(args.id.trim()).map_err(|_| {
            McpError::invalid_params(format!("invalid permission id: {}", args.id), None)
        })?;
        if let Ok(Some(request)) = self.app.deps().permissions.get(id).await
            && request.agent_id() == caller.agent_id
        {
            if let Some(autonomy) = self.app.autonomy()
                && let Err(err) = autonomy
                    .permission_unanswerable(caller.project_id, id)
                    .await
            {
                tracing::warn!(%err, "autonomy permission_unanswerable failed");
            }
            return Ok(text_err(
                "coordinator may not answer its own permission request",
            ));
        }
        Ok(map_app_result(
            self.app
                .agents()
                .answer_permission(
                    project_scope(&caller),
                    id,
                    args.choice,
                    Answerer::Coordinator,
                )
                .await,
            |request| text_ok(format!("answered {}", format_permission(&request))),
        ))
    }
}
