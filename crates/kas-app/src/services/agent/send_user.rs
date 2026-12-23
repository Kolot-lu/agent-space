//! Send a human user message with optional attachments to a live agent.

use super::AgentService;
use crate::ports::{PromptAttachment, PromptDelivery, PromptInput};
use crate::services::attachment::load_attachment;
use crate::{AppResult, ProjectScope};
use kas_domain::{AgentId, Attachment, AttachmentId};

impl AgentService {
    /// Records a user message with `attachments` and prompts the session (waking an asleep
    /// agent; queued when the live-session cap is full).
    ///
    /// Every id must exist and belong to the agent's project. Missing or foreign ids
    /// return [`crate::AppError::NotFound`] and record nothing.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] for a missing agent, session or attachment,
    /// [`crate::AppError::Domain`] on invalid transitions, or provider failures.
    pub async fn send_user_input(
        &self,
        scope: ProjectScope,
        id: AgentId,
        text: String,
        attachments: Vec<AttachmentId>,
    ) -> AppResult<PromptDelivery> {
        let agent = self.load_scoped_agent(scope, id).await?;
        let loaded = self
            .load_prompt_attachments(agent.project_id(), &attachments)
            .await?;
        self.record_user_message_with(id, &text, attachments)
            .await?;
        let redactor = match self.redaction() {
            Some(redaction) => redaction.ensure(agent.project_id()).await.ok(),
            None => None,
        };
        self.prompt_session(
            id,
            PromptInput {
                text,
                attachments: loaded,
                redactor,
            },
            true,
        )
        .await
    }

    async fn load_prompt_attachments(
        &self,
        project: kas_domain::ProjectId,
        ids: &[AttachmentId],
    ) -> AppResult<Vec<PromptAttachment>> {
        let mut loaded = Vec::with_capacity(ids.len());
        for id in ids {
            let attachment =
                load_attachment(&self.deps, ProjectScope::Project(project), *id).await?;
            loaded.push(prompt_attachment(&self.deps, &attachment));
        }
        Ok(loaded)
    }
}

fn prompt_attachment(deps: &crate::Deps, attachment: &Attachment) -> PromptAttachment {
    PromptAttachment {
        id: attachment.id(),
        name: attachment.name().to_owned(),
        mime: attachment.mime().to_owned(),
        kind: attachment.kind(),
        size: attachment.size(),
        path: deps.attachment_files.path(
            attachment.project(),
            attachment.sha256(),
            attachment.name(),
        ),
    }
}
