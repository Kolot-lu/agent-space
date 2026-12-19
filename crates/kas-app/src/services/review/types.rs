//! Review target classification and approve outcomes.

use crate::ports::BranchReview;
use kas_domain::{AgentId, RepoId, Task};

/// Where a review task's changes live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewTarget {
    /// Task has no assignee.
    NoAssignee,
    /// Assignee works in the project folder (nothing to merge).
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskReview {
    /// Task under review.
    pub task: Task,
    /// Assignee when present.
    pub agent: Option<AgentId>,
    /// Merge target classification.
    pub target: ReviewTarget,
}

/// Outcome of [`super::ReviewService::approve`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApproveOutcome {
    /// Task marked done; optional merge commit id.
    Done {
        /// Full merge commit id when a worktree was merged.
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
