//! Checkpoint list target and rollback outcome.

use crate::ports::{Checkpoint, CheckpointList};
use kas_domain::{AgentId, RepoId, TaskId};

/// Checkpoints for one checkout under a multi-checkout assignee.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoCheckpoints {
    /// Repository id.
    pub repo: RepoId,
    /// Repository display name.
    pub repo_name: String,
    /// Snapshots newest first for that checkout.
    pub list: CheckpointList,
}

/// Where checkpoints live for a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckpointTarget {
    /// Task has no assignee.
    NoAssignee,
    /// Assignee works in the project folder.
    InPlace,
    /// Assignee has one or more worktree checkouts (primary first).
    Worktrees {
        /// Per-checkout checkpoint lists.
        repos: Vec<RepoCheckpoints>,
    },
}

/// Task plus checkpoint target details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskCheckpoints {
    /// Task id.
    pub task: TaskId,
    /// Assignee when present.
    pub agent: Option<AgentId>,
    /// Checkpoint availability.
    pub target: CheckpointTarget,
}

/// Outcome of [`super::CheckpointService::rollback`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackOutcome {
    /// Backup checkpoint taken before restore (shared number across checkouts).
    pub backup: Checkpoint,
    /// Whether the assignee was paused for the rollback.
    pub paused_agent: bool,
    /// Display names of checkouts that did not have the target number.
    pub untouched: Vec<String>,
}
