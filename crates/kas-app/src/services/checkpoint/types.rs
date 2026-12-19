//! Checkpoint list target and rollback outcome.

use crate::ports::{Checkpoint, CheckpointList};
use kas_domain::{AgentId, TaskId};

/// Where checkpoints live for a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckpointTarget {
    /// Task has no assignee.
    NoAssignee,
    /// Assignee works in the project folder.
    InPlace,
    /// Assignee has a worktree; list of snapshots.
    Worktree {
        /// Snapshots newest first.
        list: CheckpointList,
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
    /// Backup checkpoint taken before restore.
    pub backup: Checkpoint,
    /// Whether the assignee was paused for the rollback.
    pub paused_agent: bool,
}
