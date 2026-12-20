//! Coordinator-question DTOs for the UI wire.

use crate::ids::{AgentId, MemoryRecordId, MessageId, ProjectId, QuestionId, TaskId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Lifecycle of a worker question on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum QuestionStatusDto {
    /// Waiting for the coordinator.
    Open,
    /// Escalated to the user.
    Escalated,
    /// Answered.
    Answered,
    /// Closed without an answer because it expired.
    Expired,
    /// Closed without an answer because it was cancelled.
    Cancelled,
}

/// Who produced an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AnswerSourceDto {
    /// The project coordinator answered.
    Coordinator,
    /// The coordinator cited a memory record.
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct QuestionAnswerDto {
    /// Answer text.
    pub text: String,
    /// Who produced the answer.
    pub source: AnswerSourceDto,
    /// When the answer was recorded.
    pub at: UnixMillis,
}

/// One coordinator question as the UI reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct QuestionDto {
    /// Question id.
    pub id: QuestionId,
    /// Owning project.
    pub project: ProjectId,
    /// Task the asker was working on, if any.
    pub task: Option<TaskId>,
    /// Worker who asked.
    pub asker: AgentId,
    /// Question text.
    pub text: String,
    /// Optional extra context.
    pub context: Option<String>,
    /// Whether the asker waited on the ask call.
    pub blocking: bool,
    /// Current status.
    pub status: QuestionStatusDto,
    /// Stored answer when the question is answered.
    pub answer: Option<QuestionAnswerDto>,
    /// Mailbox message filed to the coordinator, if any.
    pub inbox_message: Option<MessageId>,
    /// Note recorded when the question was escalated.
    pub escalate_note: Option<String>,
    /// When the question was created.
    pub created_at: UnixMillis,
    /// When the question last changed.
    pub updated_at: UnixMillis,
    /// When the question was answered.
    pub answered_at: Option<UnixMillis>,
    /// When the question was escalated.
    pub escalated_at: Option<UnixMillis>,
}

/// Optional persistence of an accepted answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SaveAsDto {
    /// Store the Q&A as a fact.
    Fact,
    /// Store the Q&A as a decision.
    Decision,
    /// Propose a rule; it stays Proposed until the user activates it.
    Rule,
}
