//! Status and answer-source types for a coordinator question.

use crate::{AgentId, MemoryRecordId, QuestionId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Lifecycle of a worker question to the coordinator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionStatus {
    /// Waiting for the coordinator.
    Open,
    /// Escalated to the user; still waiting for an answer.
    Escalated,
    /// Answered.
    Answered,
    /// Closed without an answer because it expired.
    Expired,
    /// Closed without an answer because it was cancelled.
    Cancelled,
}

impl QuestionStatus {
    /// Stable status name for errors and logs.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Escalated => "escalated",
            Self::Answered => "answered",
            Self::Expired => "expired",
            Self::Cancelled => "cancelled",
        }
    }

    /// True while the question still counts toward the open-question loop guard.
    #[must_use]
    pub const fn is_open(self) -> bool {
        matches!(self, Self::Open | Self::Escalated)
    }
}

/// Who produced the answer text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AnswerSource {
    /// The project coordinator answered.
    Coordinator,
    /// The coordinator cited an authored memory record.
    Memory {
        /// Record that supplied the answer.
        record: MemoryRecordId,
    },
    /// The coordinator relayed another agent's reply.
    Agent {
        /// Agent whose reply was relayed.
        id: AgentId,
    },
    /// The human user answered.
    User,
    /// A previous answered question with the same fingerprint.
    Previous {
        /// Earlier question whose answer was reused.
        question: QuestionId,
    },
}

/// Stored answer of a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionAnswer {
    pub(super) text: String,
    pub(super) source: AnswerSource,
    pub(super) at: OffsetDateTime,
    #[serde(default)]
    pub(super) chosen: Vec<u32>,
    #[serde(default)]
    pub(super) own_text: Option<String>,
}

impl QuestionAnswer {
    /// The answer as one text: the chosen labels and the own words.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Indices of the options the user chose.
    #[must_use]
    pub fn chosen(&self) -> &[u32] {
        &self.chosen
    }

    /// What the user wrote in their own words.
    #[must_use]
    pub fn own_text(&self) -> Option<&str> {
        self.own_text.as_deref()
    }

    /// Who produced the answer.
    #[must_use]
    pub fn source(&self) -> &AnswerSource {
        &self.source
    }

    /// When the answer was recorded.
    #[must_use]
    pub const fn at(&self) -> OffsetDateTime {
        self.at
    }

    /// Builds an answer after validating the text length.
    ///
    /// # Errors
    /// Returns [`crate::DomainError::Invalid`] when trimmed `text` is empty or longer
    /// than 4000 characters.
    pub fn new(
        text: String,
        source: AnswerSource,
        at: OffsetDateTime,
    ) -> Result<Self, crate::DomainError> {
        let text =
            super::validate::normalize_required(text, "answer", super::validate::ANSWER_MAX_CHARS)?;
        Ok(Self {
            text,
            source,
            at,
            chosen: Vec::new(),
            own_text: None,
        })
    }
}
