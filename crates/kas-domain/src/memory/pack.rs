//! Context pack assembly: display types and the renderer.

use crate::{MemoryRecordId, MessageId, TaskId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

pub use super::budget::fit_pack;

/// Pack section kinds in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

impl PackSectionKind {
    const fn heading(self) -> &'static str {
        match self {
            Self::Task => "Task",
            Self::Overview => "Overview",
            Self::Modules => "Modules",
            Self::CodeMap => "CodeMap",
            Self::Records => "Records",
            Self::Rules => "Rules",
            Self::Messages => "Messages",
            Self::Skills => "Skills",
        }
    }
}

/// Source id rendered next to a pack item.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PackSource {
    /// Task card.
    Task(TaskId),
    /// Memory record.
    Record(MemoryRecordId),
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
    Message(MessageId),
}

impl PackSource {
    fn label(&self) -> String {
        match self {
            Self::Task(id) => format!("task:{id}"),
            Self::Record(id) => format!("record:{id}"),
            Self::Summary { path } => format!("summary:{path}"),
            Self::Symbol { path, qualified } => format!("symbol:{path}:{qualified}"),
            Self::Message(id) => format!("message:{id}"),
        }
    }
}

/// One budgeted pack item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackItem {
    /// Rendered text.
    pub text: String,
    /// Estimated tokens of [`Self::text`].
    pub tokens: u32,
    /// Source identity.
    pub source: PackSource,
}

/// One pack section after budgeting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackSection {
    /// Section kind.
    pub kind: PackSectionKind,
    /// Items kept for the budget.
    pub items: Vec<PackItem>,
    /// Sum of item tokens.
    pub tokens: u32,
    /// Items left out for budget.
    pub dropped: u32,
}

/// Assembled context pack for one task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextPack {
    /// Task the pack was built for.
    pub task: TaskId,
    /// Token budget.
    pub budget: u32,
    /// Sum of kept item tokens; never exceeds [`Self::budget`].
    pub tokens: u32,
    /// Sections in display order; empty sections omitted except that a task pack always has Task when items exist.
    pub sections: Vec<PackSection>,
    /// Assembly notes such as keyword-only search.
    pub notes: Vec<String>,
    /// Build time.
    pub built_at: OffsetDateTime,
}

impl ContextPack {
    /// Renders the pack as markdown-like text with `##` headings and source ids in `[…]`.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        for (index, section) in self.sections.iter().enumerate() {
            if index > 0 {
                out.push('\n');
            }
            out.push_str("## ");
            out.push_str(section.kind.heading());
            out.push('\n');
            for item in &section.items {
                out.push_str(&item.text);
                if !item.text.ends_with('\n') {
                    out.push('\n');
                }
                out.push('[');
                out.push_str(&item.source.label());
                out.push_str("]\n");
            }
        }
        out
    }
}
