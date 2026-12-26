//! Parser that turns plan-like markdown files into phases, nodes and tasks (pure, no I/O).
//!
//! Headings become the Area → Module → Feature tree, `Phase N` headings become phases, checkbox
//! (or task-section) list items become tasks. Every item keeps its source file and line.

mod hints;
mod line;
mod outline;
mod parse;
mod preview;
mod reconcile;
mod refs;
mod status;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_extra;
#[cfg(test)]
mod tests_reconcile;
mod text;

pub use hints::ParseHints;
pub use outline::{Outline, OutlineEntry, OutlineError, OutlinePhase, outline_to_plan};
pub use parse::{parse_plan, parse_plan_with};
pub use reconcile::{
    Evidence, reconcile_import_task, reconcile_item, reconcile_spec, task_spec_text, worst_verdict,
};
pub use refs::{PlanPathError, check_plan_file_path};
pub use status::ImportStatus;

use super::{PlanNodeKind, SourceRef};
use serde::{Deserialize, Serialize};

/// Most tasks one import keeps; the rest is dropped with a warning.
pub const MAX_IMPORT_TASKS: usize = 2000;
/// Most nodes one import keeps; the rest is dropped with a warning.
pub const MAX_IMPORT_NODES: usize = 1000;
/// Longest accepted input file in bytes.
pub const MAX_IMPORT_FILE_BYTES: usize = 1024 * 1024;

/// A phase found in the markdown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportPhase {
    /// Phase number as written (`Phase 3`).
    pub number: u32,
    /// Name after the number, or `Phase N`.
    pub name: String,
    /// Where it was found.
    pub source: SourceRef,
}

/// A tree node found in the markdown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportNode {
    /// Index of the parent in [`ParsedPlan::nodes`]; `None` for a top-level area.
    pub parent: Option<usize>,
    /// Area, module or feature.
    pub kind: PlanNodeKind,
    /// Heading text without markers.
    pub title: String,
    /// Plain text under the heading (capped).
    pub description: String,
    /// Where it was found.
    pub source: SourceRef,
    /// Repo-relative paths named in the heading.
    pub paths: Vec<String>,
}

/// A task found in the markdown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportTask {
    /// Task title (at most 120 characters).
    pub title: String,
    /// Continuation text (capped).
    pub spec: String,
    /// Status read from the markdown.
    pub status: ImportStatus,
    /// True when no explicit mark was found and the status was implied.
    pub implied: bool,
    /// Index of the node it belongs to.
    pub node: Option<usize>,
    /// Number of the phase it belongs to.
    pub phase: Option<u32>,
    /// Where it was found.
    pub source: SourceRef,
    /// Repo-relative paths it names.
    pub paths: Vec<String>,
    /// Symbol names it names.
    pub symbols: Vec<String>,
    /// Mention keys (`ABC-12`, `#12`).
    pub keys: Vec<String>,
}

/// Parser output. Order is deterministic: file order, then line order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedPlan {
    /// Phases by first appearance.
    pub phases: Vec<ImportPhase>,
    /// Nodes in document order (a parent comes before its children).
    pub nodes: Vec<ImportNode>,
    /// Tasks in document order.
    pub tasks: Vec<ImportTask>,
    /// Things that were skipped or capped.
    pub warnings: Vec<String>,
    /// Headings or items that produced no title and were not mapped.
    #[serde(default)]
    pub unmapped: u32,
}
