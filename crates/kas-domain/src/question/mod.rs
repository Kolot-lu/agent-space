//! Questions of agents: to the coordinator, or to the user.

mod choices;
mod status;
mod validate;
mod waiting;

pub use choices::{QUESTION_MAX_OPTIONS, QuestionOption, check_options};
pub use status::{AnswerSource, QuestionAnswer, QuestionStatus};
pub use waiting::QuestionAsk;

use crate::{AgentId, DomainError, MessageId, ProjectId, QuestionGroupId, QuestionId, TaskId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use validate::{
    CONTEXT_MAX_CHARS, TEXT_MAX_CHARS, normalize_note, normalize_optional, normalize_required,
};

/// Normalizes question text for duplicate and previous-answer lookup.
///
/// Trims, lowercases, and collapses internal whitespace to a single space.
#[must_use]
pub fn question_fingerprint(text: &str) -> String {
    text.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Fields used to open a new [`Question`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewQuestion {
    /// Owning project.
    pub project: ProjectId,
    /// Task the asker is working on, if any.
    pub task: Option<TaskId>,
    /// Worker who asked.
    pub asker: AgentId,
    /// Question text.
    pub text: String,
    /// Optional extra context.
    pub context: Option<String>,
    /// Whether the asker waits on this call.
    pub blocking: bool,
}

/// A question of one or more agents, waiting for the coordinator or the user.
///
/// Reload from storage with serde; there are no public setters besides the
/// transition methods.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    id: QuestionId,
    project: ProjectId,
    task: Option<TaskId>,
    asker: AgentId,
    text: String,
    context: Option<String>,
    blocking: bool,
    status: QuestionStatus,
    answer: Option<QuestionAnswer>,
    fingerprint: String,
    inbox_message: Option<MessageId>,
    escalate_note: Option<String>,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    answered_at: Option<OffsetDateTime>,
    escalated_at: Option<OffsetDateTime>,
    #[serde(default)]
    options: Vec<QuestionOption>,
    #[serde(default)]
    multiple: bool,
    #[serde(default)]
    asks: Option<Vec<QuestionAsk>>,
    #[serde(default)]
    user_group: Option<QuestionGroupId>,
    #[serde(default)]
    user_position: u32,
}

impl Question {
    /// Builds an open question after validating text and optional context.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when trimmed `text` is empty or longer
    /// than 2000 characters, or when `context` is present and empty or longer
    /// than 4000 characters after trimming.
    pub fn new(
        id: QuestionId,
        input: NewQuestion,
        at: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        let text = normalize_required(input.text, "text", TEXT_MAX_CHARS)?;
        let context = normalize_optional(input.context, "context", CONTEXT_MAX_CHARS)?;
        let fingerprint = question_fingerprint(&text);
        Ok(Self {
            id,
            project: input.project,
            task: input.task,
            asker: input.asker,
            text,
            context,
            blocking: input.blocking,
            status: QuestionStatus::Open,
            answer: None,
            fingerprint,
            inbox_message: None,
            escalate_note: None,
            created_at: at,
            updated_at: at,
            answered_at: None,
            escalated_at: None,
            options: Vec::new(),
            multiple: false,
            asks: Some(vec![QuestionAsk {
                agent: input.asker,
                task: input.task,
                group: QuestionGroupId::from_uuid(id.as_uuid()),
                position: 0,
                delivered_at: None,
            }]),
            user_group: None,
            user_position: 0,
        })
    }

    /// Question identifier.
    #[must_use]
    pub const fn id(&self) -> QuestionId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub const fn project(&self) -> ProjectId {
        self.project
    }

    /// Task the asker was working on, if any.
    #[must_use]
    pub const fn task(&self) -> Option<TaskId> {
        self.task
    }

    /// Worker who asked.
    #[must_use]
    pub const fn asker(&self) -> AgentId {
        self.asker
    }

    /// Trimmed question text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Optional extra context.
    #[must_use]
    pub fn context(&self) -> Option<&str> {
        self.context.as_deref()
    }

    /// Whether the asker is waiting on this call.
    #[must_use]
    pub const fn blocking(&self) -> bool {
        self.blocking
    }

    /// Current status.
    #[must_use]
    pub const fn status(&self) -> QuestionStatus {
        self.status
    }

    /// Stored answer when [`QuestionStatus::Answered`].
    #[must_use]
    pub fn stored_answer(&self) -> Option<&QuestionAnswer> {
        self.answer.as_ref()
    }

    /// Normalized fingerprint of [`Self::text`].
    #[must_use]
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// Mailbox message filed to the coordinator, if any.
    #[must_use]
    pub const fn inbox_message(&self) -> Option<MessageId> {
        self.inbox_message
    }

    /// Note recorded when the question was escalated.
    #[must_use]
    pub fn escalate_note(&self) -> Option<&str> {
        self.escalate_note.as_deref()
    }

    /// When the question was created.
    #[must_use]
    pub const fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    /// When the question last changed.
    #[must_use]
    pub const fn updated_at(&self) -> OffsetDateTime {
        self.updated_at
    }

    /// When the question was answered.
    #[must_use]
    pub const fn answered_at(&self) -> Option<OffsetDateTime> {
        self.answered_at
    }

    /// When the question was escalated.
    #[must_use]
    pub const fn escalated_at(&self) -> Option<OffsetDateTime> {
        self.escalated_at
    }

    /// True when the status is [`QuestionStatus::Open`] or [`QuestionStatus::Escalated`].
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.status.is_open()
    }

    /// Records the coordinator inbox message id.
    pub fn set_inbox_message(&mut self, id: MessageId) {
        self.inbox_message = Some(id);
    }

    /// Moves Open or Escalated to Answered.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] when the current status cannot be answered.
    pub fn answer(
        &mut self,
        answer: QuestionAnswer,
        at: OffsetDateTime,
    ) -> Result<(), DomainError> {
        self.require_open("answer")?;
        self.keep_asks();
        self.status = QuestionStatus::Answered;
        self.answer = Some(answer);
        self.answered_at = Some(at);
        self.updated_at = at;
        Ok(())
    }

    /// Moves Open to Escalated.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `note` is longer than 500 characters,
    /// or [`DomainError::InvalidTransition`] when the question is not Open.
    pub fn escalate(
        &mut self,
        note: Option<String>,
        at: OffsetDateTime,
    ) -> Result<(), DomainError> {
        if self.status != QuestionStatus::Open {
            return Err(illegal(self.status, "escalate"));
        }
        self.escalate_note = normalize_note(note)?;
        self.status = QuestionStatus::Escalated;
        self.escalated_at = Some(at);
        self.updated_at = at;
        Ok(())
    }

    /// Moves Open or Escalated to Expired.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] when the question is already closed.
    pub fn expire(&mut self, at: OffsetDateTime) -> Result<(), DomainError> {
        self.close(QuestionStatus::Expired, "expire", at)
    }

    /// Moves Open or Escalated to Cancelled.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] when the question is already closed.
    pub fn cancel(&mut self, at: OffsetDateTime) -> Result<(), DomainError> {
        self.close(QuestionStatus::Cancelled, "cancel", at)
    }

    fn require_open(&self, command: &'static str) -> Result<(), DomainError> {
        if self.status.is_open() {
            Ok(())
        } else {
            Err(illegal(self.status, command))
        }
    }

    fn close(
        &mut self,
        status: QuestionStatus,
        command: &'static str,
        at: OffsetDateTime,
    ) -> Result<(), DomainError> {
        self.require_open(command)?;
        self.keep_asks();
        self.status = status;
        self.updated_at = at;
        Ok(())
    }
}

fn illegal(from: QuestionStatus, command: &'static str) -> DomainError {
    DomainError::InvalidTransition {
        machine: "question",
        from: from.name(),
        command,
    }
}

#[cfg(test)]
mod tests;
