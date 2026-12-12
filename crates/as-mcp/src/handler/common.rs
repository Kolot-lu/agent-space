//! Tools available to both coordinator and worker.

use crate::format::{app_err, format_agent, format_message, format_project_overview, text_ok};
use crate::handler::McpHandler;
use crate::resolve::{caller_from_ctx, parse_message_kind, parse_recipient};
use crate::tools::args::{ReadInboxArgs, SendMessageArgs};
use as_domain::Sender;
use rmcp::{
    ErrorData as McpError, RoleServer, handler::server::wrapper::Parameters, model::CallToolResult,
    service::RequestContext, tool, tool_router,
};

#[tool_router(router = common_router, vis = "pub(crate)")]
impl McpHandler {
    /// Lists agents in the caller's project.
    #[tool(description = "List agents in the project (status, role, tokens)")]
    async fn list_agents(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        match self.app.agents().list(caller.project_id).await {
            Ok(agents) => {
                if agents.is_empty() {
                    return Ok(text_ok("(no agents)"));
                }
                let lines: Vec<String> = agents.iter().map(format_agent).collect();
                Ok(text_ok(lines.join("\n")))
            }
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Sends a mailbox message from the calling agent.
    #[tool(description = "Send a mailbox message (to, kind, subject, body)")]
    async fn send_message(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SendMessageArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let to = parse_recipient(&args.to)?;
        let kind = parse_message_kind(&args.kind)?;
        match self
            .app
            .mailbox()
            .send(
                caller.project_id,
                Sender::Agent {
                    id: caller.agent_id,
                },
                to,
                kind,
                args.subject,
                args.body,
                None,
            )
            .await
        {
            Ok(stored) => Ok(text_ok(format!("sent {} message(s)", stored.len()))),
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Reads the caller's inbox.
    #[tool(description = "Read the caller's mailbox inbox")]
    async fn read_inbox(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ReadInboxArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        match self
            .app
            .mailbox()
            .inbox(caller.agent_id, args.unread_only)
            .await
        {
            Ok(messages) => {
                if messages.is_empty() {
                    return Ok(text_ok("(empty inbox)"));
                }
                let lines: Vec<String> = messages.iter().map(format_message).collect();
                Ok(text_ok(lines.join("\n")))
            }
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Lists tasks in the caller's project.
    #[tool(description = "List tasks in the project")]
    async fn list_tasks(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        match self.app.tasks().list(caller.project_id).await {
            Ok(tasks) => {
                if tasks.is_empty() {
                    return Ok(text_ok("(no tasks)"));
                }
                let lines: Vec<String> = tasks.iter().map(crate::format::format_task).collect();
                Ok(text_ok(lines.join("\n")))
            }
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Short project overview from `ProjectService`.
    #[tool(description = "Short project overview")]
    async fn get_project_overview(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        match self.app.projects().get(caller.project_id).await {
            Ok(project) => Ok(text_ok(format_project_overview(&project))),
            Err(err) => Ok(app_err(&err)),
        }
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
