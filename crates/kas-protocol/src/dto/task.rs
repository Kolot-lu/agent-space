//! Task-related DTOs on the wire.

use crate::ids::{AgentId, PhaseId, ProjectId, RepoId, TaskId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Structured task specification on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
pub struct TaskSpec {
    /// Free-form description.
    pub description: String,
    /// Ordered implementation steps.
    pub steps: Vec<String>,
    /// Files expected to change.
    pub files: Vec<String>,
    /// Acceptance criteria.
    pub acceptance: Vec<String>,
}

/// Status a blocked task returns to when unblocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ResumeStatus {
    /// Return to todo.
    Todo,
    /// Return to in progress.
    InProgress,
    /// Return to review.
    Review,
}

/// Task workflow status on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TaskStatus {
    /// Not started.
    Todo,
    /// Actively being worked.
    InProgress,
    /// Awaiting review.
    Review,
    /// Completed.
    Done,
    /// Temporarily blocked.
    Blocked {
        /// Status to restore on unblock.
        resume_to: ResumeStatus,
    },
}

/// Task snapshot on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Task {
    /// Task id.
    pub id: TaskId,
    /// Owning project id.
    pub project_id: ProjectId,
    /// Optional phase id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub phase_id: Option<PhaseId>,
    /// Task title.
    pub title: String,
    /// Task specification.
    pub spec: TaskSpec,
    /// Role that should own the work.
    pub role: String,
    /// Current workflow status.
    pub status: TaskStatus,
    /// Assigned agent, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub assignee: Option<AgentId>,
    /// Upstream task dependencies.
    pub depends_on: Vec<TaskId>,
    /// Accumulated active work time in milliseconds.
    pub active_ms: u64,
    /// Optional completion summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub summary: Option<String>,
}

/// One path changed on the agent branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FileChange {
    /// Path relative to the repository root.
    pub path: String,
    /// Lines added (`0` when unknown).
    pub added: u32,
    /// Lines removed (`0` when unknown).
    pub removed: u32,
    /// True when git reports the file as binary.
    pub binary: bool,
}

/// Read-only snapshot of an agent branch against the repo default branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BranchReview {
    /// Agent branch name.
    pub branch: String,
    /// Repository default branch (merge target).
    pub target: String,
    /// Commits reachable from `branch` but not from `target`.
    pub commits_ahead: u32,
    /// Combined file stats.
    pub files: Vec<FileChange>,
    /// Dirty paths in the worktree.
    pub uncommitted_files: u32,
    /// Paths that would conflict when merging into `target`.
    pub conflicts: Vec<String>,
}

/// Where a review task's changes live.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ReviewTarget {
    /// Task has no assignee.
    NoAssignee,
    /// Assignee works in the project folder.
    InPlace,
    /// Assignee has a worktree of one project repo.
    Worktree {
        /// Repository id.
        repo: RepoId,
        /// Repository display name.
        repo_name: String,
        /// Branch review snapshot.
        review: BranchReview,
    },
}

/// Task plus review target details.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TaskReview {
    /// Task under review.
    pub task: Task,
    /// Assignee when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub agent: Option<AgentId>,
    /// Merge target classification.
    pub target: ReviewTarget,
}

/// Outcome of approving a task in review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ApproveOutcome {
    /// Task marked done; optional merge commit id.
    Done {
        /// Full merge commit id when a worktree was merged.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        merge: Option<String>,
    },
    /// Merge refused due to conflicts; task stays in Review.
    Conflicts {
        /// Conflicted paths.
        files: Vec<String>,
    },
    /// User's checkout of the target is dirty; task stays in Review.
    TargetDirty {
        /// Dirty paths in the user repository.
        files: Vec<String>,
    },
}
