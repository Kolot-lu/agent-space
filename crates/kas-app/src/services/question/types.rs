//! Public results and save-as choices for coordinator questions.

use kas_domain::{AnswerSource, MemoryRecordId, Question, QuestionId, QuestionStatus};

/// Result of [`super::QuestionService::ask`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AskResult {
    /// The question was answered before the call returned.
    Answered {
        /// Question that was answered.
        id: QuestionId,
        /// Answer text.
        text: String,
        /// Who produced the answer.
        source: AnswerSource,
    },
    /// The question was filed for the coordinator.
    Filed {
        /// Open question id.
        id: QuestionId,
        /// Authored memory hits attached for the coordinator.
        related: Vec<(MemoryRecordId, String)>,
    },
    /// The blocking wait ended without an answer. The question stays open.
    TimedOut {
        /// Question that is still open.
        id: QuestionId,
    },
    /// The question was cancelled or expired while a waiter was subscribed.
    Closed {
        /// Question that left the open set.
        id: QuestionId,
        /// Terminal status after the close.
        status: QuestionStatus,
    },
}

/// Optional persistence of an accepted answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveAs {
    /// Store the Q&A as a fact.
    Fact,
    /// Store the Q&A as a decision.
    Decision,
    /// Propose a rule; it stays Proposed until the user activates it.
    Rule,
}

/// Answered question plus an optional save-as failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerOutcome {
    /// Question after the answer was stored.
    pub question: Question,
    /// Save-as error text when the answer itself succeeded.
    pub save_warning: Option<String>,
}
