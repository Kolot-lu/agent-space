//! A user message waiting for an agent's running turn to end.

use crate::{AgentId, AttachmentId, DomainError, QueuedPromptId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Message sent to an agent while its turn runs; delivered as the next prompt.
///
/// Holds text and/or attachment ids; at least one of them is never empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedPrompt {
    id: QueuedPromptId,
    agent: AgentId,
    text: String,
    attachments: Vec<AttachmentId>,
    created_at: OffsetDateTime,
    record_on_delivery: bool,
}

impl QueuedPrompt {
    /// Creates a queued prompt.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when both text and attachments are empty.
    pub fn new(
        id: QueuedPromptId,
        agent: AgentId,
        text: String,
        attachments: Vec<AttachmentId>,
        created_at: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        validate_content(&text, &attachments)?;
        Ok(Self {
            id,
            agent,
            text,
            attachments,
            created_at,
            record_on_delivery: true,
        })
    }

    /// Whether delivery records the message on the agent's timeline as a user message.
    /// True for new prompts; [`Self::without_record`] clears it.
    #[must_use]
    pub fn record_on_delivery(&self) -> bool {
        self.record_on_delivery
    }

    /// The same prompt, delivered without a timeline user message (agent input, or a message
    /// the timeline already shows).
    #[must_use]
    pub fn without_record(mut self) -> Self {
        self.record_on_delivery = false;
        self
    }

    /// Replaces the text (before the prompt is delivered).
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the new text is blank and there are no attachments.
    pub fn set_text(&mut self, text: String) -> Result<(), DomainError> {
        validate_content(&text, &self.attachments)?;
        self.text = text;
        Ok(())
    }

    /// Identifier.
    #[must_use]
    pub fn id(&self) -> QueuedPromptId {
        self.id
    }

    /// Target agent.
    #[must_use]
    pub fn agent(&self) -> AgentId {
        self.agent
    }

    /// Message text (may be empty when attachments carry the message).
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Attachment ids sent with the message.
    #[must_use]
    pub fn attachments(&self) -> &[AttachmentId] {
        &self.attachments
    }

    /// When the message was queued.
    #[must_use]
    pub fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }
}

fn validate_content(text: &str, attachments: &[AttachmentId]) -> Result<(), DomainError> {
    if text.trim().is_empty() && attachments.is_empty() {
        return Err(DomainError::Invalid {
            field: "text",
            reason: "must not be empty without attachments",
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn prompt(text: &str, attachments: Vec<AttachmentId>) -> Result<QueuedPrompt, DomainError> {
        QueuedPrompt::new(
            QueuedPromptId::from_uuid(Uuid::now_v7()),
            AgentId::from_uuid(Uuid::now_v7()),
            text.to_owned(),
            attachments,
            OffsetDateTime::UNIX_EPOCH,
        )
    }

    #[test]
    fn blank_text_needs_attachments() {
        assert!(prompt("  ", Vec::new()).is_err());
        let file = AttachmentId::from_uuid(Uuid::now_v7());
        assert!(prompt("", vec![file]).is_ok());
    }

    #[test]
    fn records_on_delivery_until_cleared() {
        let queued = prompt("hi", Vec::new()).expect("valid");
        assert!(queued.record_on_delivery());
        assert!(!queued.without_record().record_on_delivery());
    }

    #[test]
    fn set_text_validates() {
        let mut queued = prompt("first", Vec::new()).expect("valid");
        assert!(queued.set_text(" ".to_owned()).is_err());
        assert_eq!(queued.text(), "first");
        queued.set_text("second".to_owned()).expect("valid");
        assert_eq!(queued.text(), "second");
    }
}
