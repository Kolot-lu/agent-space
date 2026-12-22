//! Approve outcome and pull-request DTOs on the wire.

use super::task::{RepoFiles, RepoMerge};
use super::task_queued::QueuedRepoDto;
use crate::ids::RepoId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One pull request opened or updated by approve for a mapped checkout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct OpenedPrDto {
    /// Repository id.
    pub repo: RepoId,
    /// Repository display name.
    pub repo_name: String,
    /// Pull-request number (GitLab iid).
    pub number: u64,
    /// Browser URL of the pull request.
    pub url: String,
}

/// Outcome of approving a task in review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ApproveOutcome {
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
    /// Mapped checkouts have a pull request; the task stays in Review until it merges.
    PullRequests {
        /// Pull requests opened or updated, one per mapped checkout.
        prs: Vec<OpenedPrDto>,
        /// Unmapped checkouts of the same task that merged locally.
        merged: Vec<RepoMerge>,
    },
    /// Opted-in repos queued the work; the task stays in Review.
    Queued {
        /// Per-repo queue positions (primary first).
        repos: Vec<QueuedRepoDto>,
    },
}
