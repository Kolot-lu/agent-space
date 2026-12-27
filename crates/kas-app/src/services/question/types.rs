//! Public inputs, results and save-as choices for questions.

use kas_domain::{
    AnswerSource, MemoryRecordId, Question, QuestionId, QuestionOption, QuestionStatus,
};
use time::OffsetDateTime;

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
        /// Set when this is the user's answer to the same question asked before: when
        /// they gave it. It is not permission for a new action.
        earlier: Option<OffsetDateTime>,
    },
    /// The question is open: filed for the coordinator, or joined to one already asked.
    Filed {
        /// Open question id.
        id: QuestionId,
        /// Authored memory hits attached for the coordinator.
        related: Vec<(MemoryRecordId, String)>,
        /// Open questions of others, to join instead of asking the same in other words.
        others: Vec<OpenQuestion>,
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

/// Another open question, as short as a caller may see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenQuestion {
    /// Question id, to join it.
    pub id: QuestionId,
    /// Its text, cut short.
    pub text: String,
}

/// One question the coordinator puts before the user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserQuestion {
    /// Question text.
    pub text: String,
    /// What the user needs to know to answer.
    pub context: Option<String>,
    /// Proposed answers, up to five.
    pub options: Vec<QuestionOption>,
    /// Whether several options can be chosen.
    pub multiple: bool,
    /// Ask even when the user answered this text lately, as an approval needs.
    pub ask_again: bool,
}

/// What became of one question of an `ask_user` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AskedUser {
    /// Now before the user.
    Filed {
        /// New question.
        id: QuestionId,
    },
    /// The same text was open already; its answer comes to this caller too.
    Joined {
        /// The open question.
        id: QuestionId,
    },
    /// The user answered this text lately; nothing was asked.
    Answered {
        /// Question that was answered.
        id: QuestionId,
        /// What the user answered.
        text: String,
        /// When they answered.
        at: OffsetDateTime,
    },
}

/// Result of [`super::QuestionService::ask_user`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskUserOutcome {
    /// One entry per question, in the order of the call.
    pub asked: Vec<AskedUser>,
    /// Other open questions of the project.
    pub others: Vec<OpenQuestion>,
}
