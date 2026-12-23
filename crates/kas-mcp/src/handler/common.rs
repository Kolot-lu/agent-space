//! Tools available to both coordinator and worker.

use crate::format::{
    SessionNote, format_agent_with_limits, format_message, map_app_list, map_app_result, text_err,
    text_ok,
};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{
    caller_from_ctx, parse_attachment_id, parse_message_kind, parse_recipient, project_scope,
};
use crate::tools::args::{ReadInboxArgs, SendMessageArgs};
use kas_domain::{Sender, SkillName};
use schemars::JsonSchema;
use serde::Deserialize;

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
        let agents = self.app.agents();
        let (_, _, queued) = agents.slots_snapshot();
        let note = |agent: &kas_domain::Agent| {
            if let Some(index) = queued.iter().position(|start| start.agent == agent.id()) {
                SessionNote::Queued(index + 1)
            } else if !agents.has_live_session(agent.id()) {
                SessionNote::LimitAsleep
            } else {
                SessionNote::None
            }
        };
        Ok(map_app_list(
            agents.list(project).await,
            "(no agents)",
            |agent| format_agent_with_limits(agent, &limits, offset, note(agent)),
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
                    project_scope(&caller),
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

    /// Returns the body of a skill assigned to the caller's role or current task.
    #[tool(description = "Load an assigned skill by name (body and file list)")]
    async fn get_skill(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetSkillArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let Some(tooling) = self.app.tooling() else {
            return Ok(text_err("skills are not available"));
        };
        let name = SkillName::new(args.name.trim())
            .map_err(|err| McpError::invalid_params(err.to_string(), None))?;
        Ok(map_app_result(
            tooling
                .get_skill(project_scope(&caller), caller.agent_id, &name)
                .await,
            |text| text_ok(format_skill_text(&text)),
        ))
    }
}

/// `get_skill` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct GetSkillArgs {
    /// Skill name.
    pub name: String,
}

fn format_skill_text(text: &kas_app::ports::SkillText) -> String {
    if text.files.is_empty() {
        return text.body.clone();
    }
    format!("{}\nfiles: {}", text.body, text.files.join(", "))
}
