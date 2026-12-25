//! Mailbox message DTOs on the wire.

use crate::ids::{
    AgentId, ChangesetId, MemoryRecordId, MessageId, ProjectId, QuestionId, UnixMillis,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Who sent a message.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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
        name: String,
    },
    /// Every agent in the project.
    Broadcast,
}

/// Semantic kind of a mailbox message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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

/// Project page a message points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MessagePageDto {
    /// Project secrets.
    Secrets,
    /// Project repositories and role access.
    Repositories,
}

/// The item or page a message is about, so the user can act on it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MessageTargetDto {
    /// A settings changeset.
    Changeset {
        /// Changeset id.
        id: ChangesetId,
    },
    /// One rule (usually a proposal).
    Rule {
        /// Rule record id.
        id: MemoryRecordId,
    },
    /// All proposed rules of the project.
    RuleProposals,
    /// A question.
    Question {
        /// Question id.
        id: QuestionId,
    },
    /// A project page.
    Page {
        /// Page to open.
        page: MessagePageDto,
    },
}

/// Mailbox message on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Message {
    /// Message id.
    pub id: MessageId,
    /// Owning project id.
    pub project_id: ProjectId,
    /// Sender.
    pub from: Sender,
    /// Recipient.
    pub to: Recipient,
    /// Message kind.
    pub kind: MessageKind,
    /// Subject line.
    pub subject: String,
    /// Body text.
    pub body: String,
    /// Optional reply target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reply_to: Option<MessageId>,
    /// Creation time as Unix milliseconds.
    pub created_at: UnixMillis,
    /// First read time, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub read_at: Option<UnixMillis>,
    /// Item or page the message is about, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub target: Option<MessageTargetDto>,
}
