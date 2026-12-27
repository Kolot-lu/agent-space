//! Question DTOs for the UI wire.

use crate::ids::{
    AgentId, MemoryRecordId, MessageId, ProjectId, QuestionGroupId, QuestionId, TaskId, UnixMillis,
};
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

/// One answer a question proposes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct QuestionOptionDto {
    /// Short name.
    pub label: String,
    /// What choosing it means.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// The asker would choose this one.
    pub recommended: bool,
}

/// Stored answer of a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct QuestionAnswerDto {
    /// The answer as one text: chosen labels and own words.
    pub text: String,
    /// Indices of the options the user chose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub chosen: Option<Vec<u32>>,
    /// What the user wrote in their own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub own_text: Option<String>,
    /// Who produced the answer.
    pub source: AnswerSourceDto,
    /// When the answer was recorded.
    pub at: UnixMillis,
}

/// One question as the UI reads it. It waits for the user when its status is
/// `escalated`; `open` waits for the coordinator.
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
    /// Proposed answers. Free text is always possible as well.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub options: Option<Vec<QuestionOptionDto>>,
    /// Whether several options can be chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub multiple: Option<bool>,
    /// Questions with the same group were asked in one call.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub group: Option<QuestionGroupId>,
    /// Place within the group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub position: Option<u32>,
    /// Everybody waiting for the answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub waiting: Option<Vec<AgentId>>,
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
