//! Plan node kinds, paths, stored nodes, inputs, edges and estimates.

use crate::ids::{MemoryRecordId, PlanNodeId, ProjectId, RepoId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Kind of a plan node. Levels run Product 0 … Feature 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PlanNodeKind {
    /// Single product root of a project.
    Product,
    /// Product area.
    Area,
    /// Module inside an area or the product.
    Module,
    /// Feature; features may nest.
    Feature,
}

/// Repo-relative path linked to a plan node.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct PlanPath {
    /// Repository the path belongs to, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repo: Option<RepoId>,
    /// Path with `/` separators, no `..` components.
    pub path: String,
}

/// Origin of an imported plan node.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct SourceRef {
    /// Source file path.
    pub file: String,
    /// 1-based line in `file`, or 0 when unknown.
    pub line: u32,
}

/// Result of checking imported status against the code map and git history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Reconciliation {
    /// Imported status matches the evidence.
    Confirmed,
    /// Marked done, but evidence looks missing.
    MarkedDoneLooksMissing,
    /// Marked todo, but evidence looks done.
    MarkedTodoLooksDone,
    /// Not enough evidence to decide.
    Unknown,
}

/// Relation between two plan nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    /// `from` depends on `to`.
    DependsOn,
    /// `from` uses `to`.
    Uses,
}

/// Directed edge between two distinct plan nodes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct PlanEdge {
    /// Source node.
    pub from: PlanNodeId,
    /// Target node.
    pub to: PlanNodeId,
    /// Relation kind.
    pub kind: EdgeKind,
}

/// T-shirt size of a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TaskSize {
    /// About two hours.
    S,
    /// About six hours.
    M,
    /// About sixteen hours.
    L,
}

/// Coordinator estimate: a size or an hour value in `(0, 1000]`.
/// Serde shapes: `{"size":"m"}` or `{"hours":3.5}`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Estimate {
    /// Size bucket.
    Size(TaskSize),
    /// Explicit hours in `(0, 1000]`.
    Hours(f64),
}

impl PartialEq for Estimate {
    fn eq(&self, other: &Self) -> bool {
        match (*self, *other) {
            (Self::Size(left), Self::Size(right)) => left == right,
            (Self::Hours(left), Self::Hours(right)) => left.to_bits() == right.to_bits(),
            _ => false,
        }
    }
}

impl Eq for Estimate {}

/// Stored plan node on the wire.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct PlanNode {
    /// Node id.
    pub id: PlanNodeId,
    /// Owning project.
    pub project_id: ProjectId,
    /// Parent node, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub parent: Option<PlanNodeId>,
    /// Node kind.
    pub kind: PlanNodeKind,
    /// Title.
    pub title: String,
    /// Description.
    pub description: String,
    /// Stack labels.
    pub stack: Vec<String>,
    /// Linked paths.
    pub paths: Vec<PlanPath>,
    /// Linked decisions.
    pub decisions: Vec<MemoryRecordId>,
    /// Primary repository, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repo: Option<RepoId>,
    /// Sibling order.
    pub order: u32,
    /// Import origin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<SourceRef>,
    /// Last reconciliation result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reconciliation: Option<Reconciliation>,
    /// Whether a mismatch was accepted.
    pub reconciliation_accepted: bool,
    /// Creation time as Unix milliseconds.
    pub created_at: UnixMillis,
    /// Last update time as Unix milliseconds.
    pub updated_at: UnixMillis,
}

/// Fields for creating or updating a plan node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlanNodeInput {
    /// Parent node. `None` only for the product root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub parent: Option<PlanNodeId>,
    /// Node kind.
    pub kind: PlanNodeKind,
    /// Title.
    pub title: String,
    /// Description.
    pub description: String,
    /// Stack labels.
    pub stack: Vec<String>,
    /// Linked paths.
    pub paths: Vec<PlanPath>,
    /// Linked decision records.
    pub decisions: Vec<MemoryRecordId>,
    /// Primary repository, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repo: Option<RepoId>,
    /// Sibling order. Omitted means append after the last sibling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub order: Option<u32>,
}

/// Count of nodes removed by a delete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlanDeleted {
    /// Number of deleted nodes, including the requested node.
    pub count: u32,
}
