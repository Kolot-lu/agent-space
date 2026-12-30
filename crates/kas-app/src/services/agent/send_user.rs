//! Send a human user message with optional attachments to a live agent.

use super::AgentService;
use super::steer::Incoming;
use crate::ports::{PromptAttachment, PromptDelivery};
use crate::services::attachment::load_attachment;
use crate::{AppResult, ProjectScope};
use kas_domain::{AgentId, Attachment, AttachmentId};

impl AgentService {
    /// Sends a human user message with `attachments`: prompts an idle agent (waking an asleep
    /// one; queued when the live-session cap is full), steers a running turn when the provider
    /// can, and otherwise queues it until the turn ends. The timeline records the message when
    /// the agent receives it.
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
        if agent.kind() == kas_domain::AgentKind::Coordinator {
            self.user_replied_to(id).await;
        }
        self.load_prompt_attachments(agent.project_id(), &attachments)
            .await?;
        let incoming = Incoming {
            text,
            attachments,
            record: true,
        };
        self.deliver(id, incoming).await
    }

    pub(super) async fn load_prompt_attachments(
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
