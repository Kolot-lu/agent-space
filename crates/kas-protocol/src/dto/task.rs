//! Task-related DTOs on the wire.

use crate::dto::Sender;
use crate::ids::{AgentId, PhaseId, ProjectId, RepoId, TaskId, UnixMillis};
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
    /// No longer wanted: never merged and not counted as work.
    Cancelled,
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
    /// Changes of the title and description, oldest first; absent when never changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub edits: Option<Vec<TaskEdit>>,
    /// Present and true when the text changed after the work in review was handed in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text_changed_after_hand_in: Option<bool>,
    /// Present while the task is cancelled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cancellation: Option<TaskCancellation>,
    /// What was decided after the task was written, oldest first; absent when nothing was.
    /// Their number in [`Command::RemoveTaskDecision`](crate::Command::RemoveTaskDecision)
    /// counts from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub decisions: Option<Vec<TaskDecision>>,
    /// Links to other tasks besides `depends_on`, which is the `needs` kind; absent when
    /// there are none. A `with` link is stored on one of the two tasks and holds for both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub links: Option<Vec<TaskLink>>,
}

/// How one task relates to another. No kind stops an agent from starting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TaskLinkKind {
    /// The task needs the other one first.
    Needs,
    /// The two belong together.
    With,
    /// The task follows up on the other one.
    FollowUpOf,
}

/// A link to another task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TaskLink {
    /// How they relate.
    pub kind: TaskLinkKind,
    /// The other task.
    pub task: TaskId,
}

/// One decision about a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TaskDecision {
    /// When it was added.
    pub at: UnixMillis,
    /// Who added it.
    pub by: Sender,
    /// What was decided.
    pub text: String,
}

/// Who gave a task up, when and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TaskCancellation {
    /// When it was cancelled.
    pub at: UnixMillis,
    /// Who cancelled it.
    pub by: Sender,
    /// Why, when said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<String>,
}

/// One change of a task's text: who made it and what it replaced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TaskEdit {
    /// When it was changed.
    pub at: UnixMillis,
    /// Who changed it.
    pub by: Sender,
    /// The replaced title, when the title changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub old_title: Option<String>,
    /// The replaced description, when the description changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub old_description: Option<String>,
    /// A decision that was taken back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub removed_decision: Option<String>,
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

/// One repository's branch review under a multi-checkout assignee.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RepoReview {
    /// Repository id.
    pub repo: RepoId,
    /// Repository display name.
    pub repo_name: String,
    /// Branch review snapshot for that checkout.
    pub review: BranchReview,
}

/// Where a review task's changes live.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ReviewTarget {
    /// Task has no assignee.
    NoAssignee,
    /// Assignee works in the project folder.
    InPlace,
    /// Assignee has one or more worktree checkouts (primary first).
    Worktrees {
        /// Per-checkout reviews.
        repos: Vec<RepoReview>,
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
    /// Other unapproved tasks of the agent whose work may be part of the diff.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub may_include: Option<Vec<String>>,
}

/// One repository merge result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RepoMerge {
    /// Repository id.
    pub repo: RepoId,
    /// Repository display name.
    pub repo_name: String,
    /// Merge commit id, or `None` when there was nothing to merge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub commit: Option<String>,
}

/// Conflict or dirty paths scoped to one repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RepoFiles {
    /// Repository id.
    pub repo: RepoId,
    /// Repository display name.
    pub repo_name: String,
    /// Paths in that repository.
    pub files: Vec<String>,
}

/// One worktree snapshot for a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Checkpoint {
    /// 1-based number per task.
    pub number: u32,
    /// Commit subject / user-facing label.
    pub label: String,
    /// Committer unix seconds.
    pub created_at: i64,
    /// Snapshot commit id.
    pub commit: String,
    /// Branch HEAD at snapshot time.
    pub head: String,
    /// Changed paths vs the previous checkpoint (or head for the oldest).
    pub files: u32,
    /// Lines added in that comparison.
    pub added: u32,
    /// Lines removed in that comparison.
    pub removed: u32,
}

/// Checkpoints for one task, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CheckpointList {
    /// Snapshots newest first.
    pub items: Vec<Checkpoint>,
    /// Newest matching current worktree, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub current: Option<u32>,
}

/// Checkpoints for one checkout under a multi-checkout assignee.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RepoCheckpoints {
    /// Repository id.
    pub repo: RepoId,
    /// Repository display name.
    pub repo_name: String,
    /// Snapshots newest first for that checkout.
    pub list: CheckpointList,
}

/// Where checkpoints live for a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TaskCheckpoints {
    /// Task id.
    pub task: TaskId,
    /// Assignee when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub agent: Option<AgentId>,
    /// Checkpoint availability.
    pub target: CheckpointTarget,
}

/// Outcome of rolling back to a checkpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RollbackOutcome {
    /// Backup checkpoint taken before restore.
    pub backup: Checkpoint,
    /// Whether the assignee was paused for the rollback.
    pub paused_agent: bool,
    /// Display names of checkouts that did not have the target number.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub untouched: Vec<String>,
}
