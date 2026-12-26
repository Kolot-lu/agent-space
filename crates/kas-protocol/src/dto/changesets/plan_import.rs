//! Summary of a plan import as the Changes screen shows it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One imported item whose markdown status disagrees with the code map or git history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ImportMismatchDto {
    /// Task title.
    pub title: String,
    /// Source file the item was read from.
    pub file: String,
    /// Line in `file`, or 0.
    pub line: u32,
    /// `marked_done_looks_missing` or `marked_todo_looks_done`.
    pub verdict: String,
}

/// Counts and mismatches of a plan import. The parsed plan itself never goes over the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ImportPlanSummaryDto {
    /// Phases found.
    pub phases: u32,
    /// Nodes found.
    pub nodes: u32,
    /// Tasks found.
    pub tasks: u32,
    /// Tasks marked done.
    pub done: u32,
    /// Tasks marked in progress.
    pub in_progress: u32,
    /// Source files, without duplicates.
    pub files: Vec<String>,
    /// Mismatches, at most 50.
    pub mismatches: Vec<ImportMismatchDto>,
    /// Mismatches beyond the listed ones.
    pub more_mismatches: u32,
}
