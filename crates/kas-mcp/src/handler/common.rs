//! Tools available to both coordinator and worker.

use crate::format::{
    format_agent_with_limits, format_message, format_project_overview, map_app_list,
    map_app_result, text_ok,
};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{caller_from_ctx, parse_attachment_id, parse_message_kind, parse_recipient};
use crate::tools::args::{ReadInboxArgs, SendMessageArgs};
use kas_domain::Sender;

#[tool_router(router = common_router, vis = "pub(crate)")]
impl McpHandler {
    /// Lists agents in the caller's project.
    #[tool(description = "List agents in the project (status, role, tokens)")]
    async fn list_agents(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let project = caller_from_ctx(&ctx, &self.tokens)?.project_id;
        let limits = match self.app.limits().list().await {
            Ok(limits) => limits,
            Err(err) => {
                tracing::warn!(%err, "list_agents: limits list failed; omitting wait times");
                Vec::new()
            }
        };
        let offset = self.app.local_offset();
        Ok(map_app_list(
            self.app.agents().list(project).await,
            "(no agents)",
            |agent| format_agent_with_limits(agent, &limits, offset),
        ))
    }

    /// Sends a mailbox message from the calling agent.
    #[tool(
        description = "Send a mailbox message (to, kind, subject, body). Optional attachments is a list of attachment ids in this project."
    )]
    async fn send_message(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SendMessageArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let to = parse_recipient(&args.to)?;
        let kind = parse_message_kind(&args.kind)?;
        let mut attachments = Vec::with_capacity(args.attachments.len());
        for raw in &args.attachments {
            attachments.push(parse_attachment_id(raw)?);
        }
        Ok(map_app_result(
            self.app
                .mailbox()
                .send_with_attachments(
                    caller.project_id,
                    Sender::Agent {
                        id: caller.agent_id,
                    },
                    to,
                    kind,
                    args.subject,
                    args.body,
                    None,
                    attachments,
                )
                .await,
            |stored| text_ok(format!("sent {} message(s)", stored.len())),
        ))
    }

    /// Reads the caller's inbox.
    #[tool(description = "Read the caller's mailbox inbox")]
    async fn read_inbox(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ReadInboxArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        Ok(map_app_list(
            self.app
                .mailbox()
                .inbox(caller.agent_id, args.unread_only)
                .await,
            "(empty inbox)",
            format_message,
        ))
    }

    /// Lists tasks in the caller's project.
    #[tool(description = "List tasks in the project")]
    async fn list_tasks(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        Ok(map_app_list(
            self.app
                .tasks()
                .list(caller_from_ctx(&ctx, &self.tokens)?.project_id)
                .await,
            "(no tasks)",
            crate::format::format_task,
        ))
    }

    /// Short project overview from `ProjectService`.
    #[tool(description = "Short project overview")]
    async fn get_project_overview(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        Ok(map_app_result(
            self.app.projects().get(caller.project_id).await,
            |project| text_ok(format_project_overview(&project)),
        ))
    }

    /// Returns the caller's agent id and toolset (identity check).
    #[tool(description = "Return caller agent id and toolset from the bearer token")]
    async fn whoami(&self, ctx: RequestContext<RoleServer>) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        Ok(text_ok(format!(
            "agent_id={} project_id={} toolset={}",
            caller.agent_id,
            caller.project_id,
            caller.toolset.as_str()
        )))
    }
}
