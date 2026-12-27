//! Review target classification and approve outcomes.

use crate::ports::BranchReview;
use kas_domain::{AgentId, RepoId, Task};

/// One repository's branch review under a multi-checkout assignee.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoReview {
    /// Repository id.
    pub repo: RepoId,
    /// Repository display name.
    pub repo_name: String,
    /// Branch review snapshot for that checkout.
    pub review: BranchReview,
}

/// Where a review task's changes live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewTarget {
    /// Task has no assignee.
    NoAssignee,
    /// Assignee works in the project folder (nothing to merge).
    InPlace,
    /// Assignee has one or more worktree checkouts (primary first).
    Worktrees {
        /// Per-checkout reviews; empty-repo / nothing-to-merge entries stay listed.
        repos: Vec<RepoReview>,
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
    /// Other unapproved tasks of the agent whose work may be part of the diff.
    pub may_include: Vec<String>,
}

/// One repository merge result under [`ApproveOutcome::Done`] / [`ApproveOutcome::Partial`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoMerge {
    /// Repository id.
    pub repo: RepoId,
    /// Repository display name.
    pub repo_name: String,
    /// Merge commit id, or `None` when there was nothing to merge.
    pub commit: Option<String>,
    /// What the merge left out, or why there was none.
    pub note: Option<String>,
}

/// A pull request opened (or updated) by approve for one checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedPr {
    /// Repository id.
    pub repo: RepoId,
    /// Repository display name.
    pub repo_name: String,
    /// Pull-request number (GitLab iid).
    pub number: u64,
    /// Browser URL of the pull request.
    pub url: String,
}

/// Conflict or dirty paths scoped to one repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoFiles {
    /// Repository id.
    pub repo: RepoId,
    /// Repository display name.
    pub repo_name: String,
    /// Paths in that repository.
    pub files: Vec<String>,
}

/// Outcome of [`super::ReviewService::approve`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApproveOutcome {
    /// Opted-in repos queued the work; the task stays in Review.
    Queued {
        /// Per-repo queue positions (primary first).
        repos: Vec<crate::services::merge_queue::QueuedRepo>,
    },
    /// Mapped checkouts have a pull request; the task stays in Review until it is merged.
    PullRequests {
        /// Pull requests opened or updated, one per mapped checkout.
        prs: Vec<OpenedPr>,
        /// Unmapped checkouts of the same task that merged locally.
        merged: Vec<RepoMerge>,
    },
    /// Every checkout merged or had nothing to merge; task marked done.
    Done {
        /// Per-checkout merge results (primary first).
        merges: Vec<RepoMerge>,
    },
    /// Pre-check found conflicts; nothing merged; task stays in Review.
    Conflicts {
        /// Every affected repository.
        repos: Vec<RepoFiles>,
    },
    /// Pre-check found a dirty user target; nothing merged; task stays in Review.
    TargetDirty {
        /// Every affected repository.
        repos: Vec<RepoFiles>,
    },
    /// A merge failed after a clean pre-check; earlier merges stay; task stays in Review.
    Partial {
        /// Checkouts that already merged successfully.
        merged: Vec<RepoMerge>,
        /// Checkout where merging stopped.
        stopped: RepoFiles,
        /// Short reason for the stop.
        reason: String,
    },
}
