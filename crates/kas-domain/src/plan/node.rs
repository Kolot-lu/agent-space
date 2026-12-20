//! Plan tree node kinds, paths, reconciliation and dependency edges.

use crate::{DomainError, MemoryRecordId, PlanNodeId, RepoId};
use serde::{Deserialize, Serialize};

pub use super::entity::PlanNode;

/// Kind of a plan node. Levels run Product 0 … Feature 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

impl PlanNodeKind {
    /// Depth in the Product → Area → Module → Feature ladder.
    #[must_use]
    pub const fn level(self) -> u8 {
        match self {
            Self::Product => 0,
            Self::Area => 1,
            Self::Module => 2,
            Self::Feature => 3,
        }
    }
}

/// Repo-relative path linked to a plan node.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlanPath {
    /// Repository the path belongs to, if known.
    pub repo: Option<RepoId>,
    /// Path with `/` separators, no `..` components.
    pub path: String,
}

/// Origin of an imported plan node.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SourceRef {
    /// Source file path.
    pub file: String,
    /// 1-based line in `file`, or 0 when unknown.
    pub line: u32,
}

/// Result of checking imported status against the code map and git history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

impl Reconciliation {
    pub(super) const fn is_mismatch(self) -> bool {
        matches!(
            self,
            Self::MarkedDoneLooksMissing | Self::MarkedTodoLooksDone
        )
    }
}

/// Unvalidated fields for creating or updating a [`PlanNode`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeInput {
    /// Parent node. `None` only for the product root.
    pub parent: Option<PlanNodeId>,
    /// Node kind.
    pub kind: PlanNodeKind,
    /// Title, trimmed to 1..=120 characters.
    pub title: String,
    /// Description, at most 4000 characters.
    pub description: String,
    /// Stack labels, at most 12 items of 1..=40 characters.
    pub stack: Vec<String>,
    /// Linked paths, at most 50.
    pub paths: Vec<PlanPath>,
    /// Linked decision records, at most 20.
    pub decisions: Vec<MemoryRecordId>,
    /// Primary repository, if any.
    pub repo: Option<RepoId>,
    /// Sibling order. `None` means append after the last sibling (service).
    pub order: Option<u32>,
}

/// Checks that `child` may sit under `parent`.
///
/// Product is the only kind without a parent. Otherwise the child level is greater
/// than the parent level, or both are Feature. Levels may be skipped.
///
/// # Errors
/// Returns [`DomainError::Invalid`] when the pairing is illegal.
pub fn check_parent(child: PlanNodeKind, parent: Option<PlanNodeKind>) -> Result<(), DomainError> {
    super::validate::check_parent_presence(child, parent.is_some())?;
    match parent {
        None => Ok(()),
        Some(parent)
            if child.level() > parent.level()
                || (child == PlanNodeKind::Feature && parent == PlanNodeKind::Feature) =>
        {
            Ok(())
        }
        Some(_) => Err(DomainError::Invalid {
            field: "parent",
            reason: "child kind must be below the parent, or both features",
        }),
    }
}

/// Relation between two plan nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    /// `from` depends on `to`.
    DependsOn,
    /// `from` uses `to`.
    Uses,
}

/// Directed edge between two distinct plan nodes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlanEdge {
    /// Source node.
    pub from: PlanNodeId,
    /// Target node.
    pub to: PlanNodeId,
    /// Relation kind.
    pub kind: EdgeKind,
}
