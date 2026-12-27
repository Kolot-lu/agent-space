//! Tools available to both coordinator and worker.

use crate::format::{
    SessionNote, app_err, format_agent_with_limits, format_held_mail, format_message_full,
    format_message_page, map_app_list, map_app_result, text_err, text_ok,
};
use crate::handler::McpHandler;
use crate::handler::message_target::{check_target_in_project, parse_message_target};
use crate::handler::tool_prelude::*;
use crate::resolve::{
    caller_from_ctx, parse_attachment_id, parse_message_id, parse_message_kind, parse_recipient,
    project_scope,
};
use crate::tools::args::{ReadInboxArgs, SendMessageArgs};
use kas_app::MessageDraft;
use kas_domain::{Sender, SkillName};
use schemars::JsonSchema;
use serde::Deserialize;
use std::fmt::Write as _;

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
            SessionNote::of(agent.id(), &queued, agents.has_live_session(agent.id()))
        };
        Ok(map_app_list(
            agents.list(project).await,
            "(no agents)",
            |agent| {
                let mut line = format_agent_with_limits(agent, &limits, offset, note(agent));
                if let Some(until) = self.app.mailbox().held_until(agent.id()) {
                    line.push(' ');
                    line.push_str(&format_held_mail(until, offset));
                }
                line
            },
        ))
    }

    /// Sends a mailbox message from the calling agent.
    #[tool(
        description = "Send a mailbox message (to, kind, subject, body). Optional attachments is a list of attachment ids in this project. Optional target names what the message is about (changeset:<id>, rule:<id>, rule_proposals, question:<id>, page:secrets, page:repositories) so the user gets Approve/Reject or Open on it; set it whenever the message asks the user to review a changeset, rules or a question."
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
        let target = args
            .target
            .as_deref()
            .map(parse_message_target)
            .transpose()?;
        if let Some(target) = target
            && let Err(err) = check_target_in_project(&self.app, caller.project_id, target).await
        {
            return Ok(app_err(&err));
        }
        let draft = MessageDraft {
            kind,
            subject: args.subject,
            body: args.body,
            reply_to: None,
            attachments,
            target,
        };
        Ok(map_app_result(
            self.app
                .mailbox()
                .send_draft(
                    project_scope(&caller),
                    caller.project_id,
                    Sender::Agent {
                        id: caller.agent_id,
                    },
                    to,
                    draft,
                )
                .await,
            |stored| text_ok(sent_reply(&self.app, &stored)),
        ))
    }

    /// Reads the caller's inbox.
    #[tool(
        description = "Read the caller's mailbox inbox with full bodies. A long inbox is paged: pass after=<message id> for the next messages, or id=<message id> for one message."
    )]
    async fn read_inbox(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ReadInboxArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let id = args.id.as_deref().map(parse_message_id).transpose()?;
        let after = args.after.as_deref().map(parse_message_id).transpose()?;
        // One message by id may already be read, so look through the whole inbox.
        let unread_only = args.unread_only && id.is_none();
        let messages = match self.app.mailbox().inbox(caller.agent_id, unread_only).await {
            Ok(messages) => messages,
            Err(err) => return Ok(app_err(&err)),
        };
        if let Some(id) = id {
            return Ok(match messages.iter().find(|message| message.id() == id) {
                Some(message) => text_ok(format_message_full(message)),
                None => text_err(format!("message `{id}` is not in your inbox")),
            });
        }
        let start = match after {
            Some(after) => match messages.iter().position(|message| message.id() == after) {
                Some(index) => index + 1,
                None => return Ok(text_err(format!("message `{after}` is not in this list"))),
            },
            None => 0,
        };
        let rest = messages.get(start..).unwrap_or_default();
        Ok(if rest.is_empty() {
            text_ok("(empty inbox)")
        } else {
            text_ok(format_message_page(rest))
        })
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

/// The send confirmation, naming every recipient whose delivery is held.
fn sent_reply(app: &crate::app::McpApp, stored: &[kas_domain::Message]) -> String {
    let mut text = format!("sent {} message(s)", stored.len());
    for message in stored {
        if let kas_domain::Recipient::Agent { id } = message.to()
            && let Some(until) = app.mailbox().held_until(*id)
        {
            let held = format_held_mail(until, app.local_offset());
            let _ = write!(
                text,
                "\ndelivery to {id}: {held}, or until one of you works (mail loop)"
            );
        }
    }
    text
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
