//! Task context pack views returned by `get_task_context`.

use crate::ids::{AgentId, MemoryRecordId, MessageId, TaskId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Whether the view is the delivered snapshot or a live rebuild.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TaskContextKind {
    /// Pack stored when the task was assigned.
    AtStart,
    /// Pack built just now.
    Live,
}

/// One context pack as shown on the task card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TaskContextView {
    /// Snapshot versus live build.
    pub kind: TaskContextKind,
    /// Agent that received the snapshot; absent for a live build.
    pub agent_id: Option<AgentId>,
    /// Delivery time of the snapshot; absent for a live build.
    pub delivered_at: Option<UnixMillis>,
    /// Token budget used to build the pack.
    pub budget: u32,
    /// Tokens kept in the pack.
    pub tokens: u32,
    /// Sections in pack order.
    pub sections: Vec<PackSectionView>,
    /// Assembly notes such as keyword-only search.
    pub notes: Vec<String>,
}

/// Pack section kinds in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PackSectionKind {
    /// Task card and acceptance.
    Task,
    /// Project overview summary.
    Overview,
    /// Module summaries.
    Modules,
    /// Code-map signatures.
    CodeMap,
    /// Related memory records.
    Records,
    /// Active rules.
    Rules,
    /// Unread messages.
    Messages,
    /// Assigned skills listed when they were not copied into a worktree.
    Skills,
}

/// One pack section after budgeting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PackSectionView {
    /// Section kind.
    pub kind: PackSectionKind,
    /// Tokens kept in this section.
    pub tokens: u32,
    /// Items left out for budget.
    pub dropped: u32,
    /// Items kept for the budget.
    pub items: Vec<PackItemView>,
}

/// One budgeted pack item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PackItemView {
    /// Rendered text.
    pub text: String,
    /// Estimated tokens of [`Self::text`].
    pub tokens: u32,
    /// Source identity.
    pub source: PackSourceView,
}

/// Source id shown next to a pack item.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PackSourceView {
    /// Task card.
    Task {
        /// Task id.
        id: TaskId,
    },
    /// Memory record.
    Record {
        /// Record id.
        id: MemoryRecordId,
    },
    /// Module or project summary.
    Summary {
        /// Folder path; `""` is the project overview.
        path: String,
    },
    /// Code-map symbol.
    Symbol {
        /// File path.
        path: String,
        /// Qualified name.
        qualified: String,
    },
    /// Mailbox message.
    Message {
        /// Message id.
        id: MessageId,
    },
}
