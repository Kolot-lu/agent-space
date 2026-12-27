//! Mailbox send and send-with-attachments.

use super::MailboxService;
use crate::services::attachment::load_attachment;
use crate::{AppResult, ProjectScope};
use kas_domain::{
    AgentId, AttachmentId, Message, MessageId, MessageKind, MessageTarget, ProjectId, Recipient,
    Sender,
};

/// Content of one message as the sender writes it; fanned out to every recipient.
#[derive(Debug, Clone)]
pub struct MessageDraft {
    /// Message kind.
    pub kind: MessageKind,
    /// Subject line.
    pub subject: String,
    /// Message body.
    pub body: String,
    /// Message this one answers.
    pub reply_to: Option<MessageId>,
    /// Attachment ids in the message's project.
    pub attachments: Vec<AttachmentId>,
    /// Item or page the message is about. The caller checks that it belongs to the project.
    pub target: Option<MessageTarget>,
}

impl MailboxService {
    /// Saves a system note for `agent` and, with `wake`, delivers it under the usual policy.
    /// A failed delivery is only logged: the note stays unread in the inbox.
    ///
    /// # Errors
    /// The note is not valid or could not be saved.
    pub async fn post_system_note(
        &self,
        project: ProjectId,
        agent: AgentId,
        subject: String,
        body: String,
        wake: bool,
    ) -> AppResult<()> {
        let message = Message::new(
            MessageId::from_uuid(self.deps.ids.next_uuid()),
            project,
            Sender::System,
            Recipient::Agent { id: agent },
            MessageKind::Note,
            subject,
            body,
            None,
            self.deps.clock.now(),
        )?;
        self.persist(&message).await?;
        if wake && let Err(err) = self.try_deliver_on_send(agent).await {
            tracing::warn!(agent_id = %agent, %err, "system note not delivered yet");
        }
        Ok(())
    }

    /// Fan-out: Role/Broadcast → one stored [`Message`] per matching agent.
    ///
    /// Sender [`Sender::Agent`] must exist. Direct [`Recipient::Agent`] missing → [`crate::AppError::NotFound`]
    /// before save. Publishes [`crate::AppEvent::MessageSaved`] per stored row, then runs delivery policy
    /// per recipient.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for a missing sender or direct recipient agent,
    /// [`crate::AppError::Domain`] on invalid message fields, or storage failures.
    #[allow(clippy::too_many_arguments)]
    pub async fn send(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        from: Sender,
        to: Recipient,
        kind: MessageKind,
        subject: String,
        body: String,
        reply_to: Option<MessageId>,
    ) -> AppResult<Vec<Message>> {
        self.send_with_attachments(
            scope,
            project,
            from,
            to,
            kind,
            subject,
            body,
            reply_to,
            Vec::new(),
        )
        .await
    }

    /// Like [`Self::send`], and stores `attachments` on every fanned-out message.
    ///
    /// Every id must exist and belong to `project`.
    ///
    /// # Errors
    /// Same as [`Self::send`], plus [`crate::AppError::NotFound`] for a missing or foreign attachment.
    #[allow(clippy::too_many_arguments)]
    pub async fn send_with_attachments(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        from: Sender,
        to: Recipient,
        kind: MessageKind,
        subject: String,
        body: String,
        reply_to: Option<MessageId>,
        attachments: Vec<AttachmentId>,
    ) -> AppResult<Vec<Message>> {
        let draft = MessageDraft {
            kind,
            subject,
            body,
            reply_to,
            attachments,
            target: None,
        };
        self.fan_out(scope, project, from, to, draft, false).await
    }

    /// Like [`Self::send_with_attachments`], with the content in one [`MessageDraft`]; also stores
    /// `draft.target`. This is the free mail an agent writes itself: unlike mail sent with
    /// [`Self::send`], the loop guard may hold it.
    ///
    /// # Errors
    /// Same as [`Self::send_with_attachments`].
    pub async fn send_draft(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        from: Sender,
        to: Recipient,
        draft: MessageDraft,
    ) -> AppResult<Vec<Message>> {
        self.fan_out(scope, project, from, to, draft, true).await
    }

    async fn fan_out(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        from: Sender,
        to: Recipient,
        draft: MessageDraft,
        free: bool,
    ) -> AppResult<Vec<Message>> {
        let MessageDraft {
            kind,
            subject,
            body,
            reply_to,
            attachments,
            target,
        } = draft;
        self.require_sender_exists(&from).await?;
        for id in &attachments {
            load_attachment(&self.deps, ProjectScope::Project(project), *id).await?;
        }
        let recipients = self.resolve_recipients(scope, project, &from, &to).await?;
        let created_at = self.deps.clock.now();
        let mut stored = Vec::with_capacity(recipients.len());
        for agent_id in recipients {
            let id = MessageId::from_uuid(self.deps.ids.next_uuid());
            let message = Message::new(
                id,
                project,
                from.clone(),
                Recipient::Agent { id: agent_id },
                kind,
                subject.clone(),
                body.clone(),
                reply_to,
                created_at,
            )?
            .with_attachments(attachments.clone())
            .with_target(target);
            if free {
                self.guard.mark_free(id);
            }
            self.persist(&message).await?;
            stored.push(message);
            self.try_deliver_on_send(agent_id).await?;
        }
        Ok(stored)
    }
}
