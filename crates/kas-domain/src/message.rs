//! Inter-agent and user/system mailbox messages.

use crate::{AgentId, AttachmentId, DomainError, MessageId, MessageTarget, ProjectId, RoleName};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Who sent a message.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Sender {
    /// An agent in the project.
    Agent {
        /// Sender agent id.
        id: AgentId,
    },
    /// The human user.
    User,
    /// The system / daemon.
    System,
}

/// Who should receive a message.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Recipient {
    /// A specific agent.
    Agent {
        /// Recipient agent id.
        id: AgentId,
    },
    /// Any agent with the given role.
    Role {
        /// Role name.
        name: RoleName,
    },
    /// Every agent in the project.
    Broadcast,
}

/// Semantic kind of a mailbox message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    /// A question expecting an answer.
    Question,
    /// An answer to a question.
    Answer,
    /// Hand-off of work or context.
    Handoff,
    /// Notification that a contract changed.
    ContractChanged,
    /// Free-form note.
    Note,
}

/// A mailbox message within a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    id: MessageId,
    project_id: ProjectId,
    from: Sender,
    to: Recipient,
    kind: MessageKind,
    subject: String,
    body: String,
    reply_to: Option<MessageId>,
    created_at: OffsetDateTime,
    read_at: Option<OffsetDateTime>,
    #[serde(default)]
    attachments: Vec<AttachmentId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    target: Option<MessageTarget>,
}

impl Message {
    /// Creates a message after validating subject and body.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `body` is empty after trim or `subject` exceeds 200 chars.
    // Contract constructor lists every field as a positional argument.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: MessageId,
        project_id: ProjectId,
        from: Sender,
        to: Recipient,
        kind: MessageKind,
        subject: String,
        body: String,
        reply_to: Option<MessageId>,
        created_at: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        if body.trim().is_empty() {
            return Err(DomainError::Invalid {
                field: "body",
                reason: "must not be empty",
            });
        }
        if subject.chars().count() > 200 {
            return Err(DomainError::Invalid {
                field: "subject",
                reason: "must be at most 200 characters",
            });
        }
        Ok(Self {
            id,
            project_id,
            from,
            to,
            kind,
            subject,
            body,
            reply_to,
            created_at,
            read_at: None,
            attachments: Vec::new(),
            target: None,
        })
    }

    /// Message identifier.
    #[must_use]
    pub fn id(&self) -> MessageId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    /// Sender.
    #[must_use]
    pub fn from(&self) -> &Sender {
        &self.from
    }

    /// Recipient.
    #[must_use]
    pub fn to(&self) -> &Recipient {
        &self.to
    }

    /// Message kind.
    #[must_use]
    pub fn kind(&self) -> MessageKind {
        self.kind
    }

    /// Subject line.
    #[must_use]
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// Body text.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// Optional reply target.
    #[must_use]
    pub fn reply_to(&self) -> Option<MessageId> {
        self.reply_to
    }

    /// Creation time.
    #[must_use]
    pub fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    /// First read time, if any.
    #[must_use]
    pub fn read_at(&self) -> Option<OffsetDateTime> {
        self.read_at
    }

    /// Marks the message read; later calls keep the original timestamp.
    pub fn mark_read(&mut self, at: OffsetDateTime) {
        if self.read_at.is_none() {
            self.read_at = Some(at);
        }
    }

    /// Attachment ids carried with this message.
    #[must_use]
    pub fn attachments(&self) -> &[AttachmentId] {
        &self.attachments
    }

    /// Replaces the attachment id list.
    #[must_use]
    pub fn with_attachments(mut self, attachments: Vec<AttachmentId>) -> Self {
        self.attachments = attachments;
        self
    }

    /// Item or page this message is about, if any.
    #[must_use]
    pub fn target(&self) -> Option<MessageTarget> {
        self.target
    }

    /// Sets the item or page this message is about.
    #[must_use]
    pub fn with_target(mut self, target: Option<MessageTarget>) -> Self {
        self.target = target;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::{Duration, OffsetDateTime};
    use uuid::Uuid;

    fn sample_message(body: &str) -> Result<Message, DomainError> {
        Message::new(
            MessageId::from_uuid(Uuid::nil()),
            ProjectId::from_uuid(Uuid::nil()),
            Sender::User,
            Recipient::Broadcast,
            MessageKind::Note,
            "hello".into(),
            body.into(),
            None,
            OffsetDateTime::UNIX_EPOCH,
        )
    }

    #[test]
    fn empty_body_rejected() {
        let err = sample_message("   ").unwrap_err();
        assert_eq!(
            err,
            DomainError::Invalid {
                field: "body",
                reason: "must not be empty",
            }
        );
    }

    #[test]
    fn mark_read_keeps_first_time() {
        let mut message = sample_message("body").unwrap();
        let first = OffsetDateTime::UNIX_EPOCH + Duration::seconds(1);
        let second = OffsetDateTime::UNIX_EPOCH + Duration::seconds(2);
        message.mark_read(first);
        message.mark_read(second);
        assert_eq!(message.read_at(), Some(first));
    }

    #[test]
    fn message_without_attachments_decodes() {
        let json = r#"{
            "id":"00000000-0000-0000-0000-000000000000",
            "project_id":"00000000-0000-0000-0000-000000000000",
            "from":{"type":"user"},
            "to":{"type":"broadcast"},
            "kind":"note",
            "subject":"hello",
            "body":"body",
            "reply_to":null,
            "created_at":[1970,1,0,0,0,0,0,0,0],
            "read_at":null
        }"#;
        let message: Message = serde_json::from_str(json).unwrap();
        assert_eq!(message.attachments(), []);
        assert_eq!(message.target(), None);
    }

    #[test]
    fn target_round_trips_through_json() {
        let target = MessageTarget::Changeset {
            id: crate::ChangesetId::from_uuid(Uuid::nil()),
        };
        let message = sample_message("body").unwrap().with_target(Some(target));
        let json = serde_json::to_string(&message).unwrap();
        let back: Message = serde_json::from_str(&json).unwrap();
        assert_eq!(back.target(), Some(target));
    }
}
