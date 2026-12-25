//! What a mailbox message is about, so the user can act on it from the message.

use crate::{ChangesetId, MemoryRecordId, QuestionId};
use serde::{Deserialize, Serialize};

/// Page a message points at when it has no single item to act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessagePage {
    /// Project secrets.
    Secrets,
    /// Project repositories and role access.
    Repositories,
}

/// The item or page a message refers to. Ids belong to the message's project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MessageTarget {
    /// A settings changeset waiting for review.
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
    /// A question waiting for an answer.
    Question {
        /// Question id.
        id: QuestionId,
    },
    /// A project page.
    Page {
        /// Page to open.
        page: MessagePage,
    },
}
