//! Merge-queue DTOs on the wire.

use crate::ids::{CommandId, MergeEntryId, ProjectId, RepoId, TaskId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One repository merge check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MergeCheckDto {
    /// Display name.
    pub name: String,
    /// Argument vector including the program.
    pub argv: Vec<String>,
}

/// Why a merge-queue entry stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MergeFailureDto {
    /// Candidate merge would conflict.
    Conflicts {
        /// Conflicted paths.
        files: Vec<String>,
    },
    /// A configured check did not succeed.
    CheckFailed {
        /// Check name.
        check: String,
        /// Failed command run.
        run: CommandId,
    },
    /// Target is checked out with local changes.
    TargetDirty {
        /// Dirty paths in the user's repository checkout.
        files: Vec<String>,
    },
    /// Advance lost the race the maximum number of times.
    TargetMoving,
    /// Port or runtime failure.
    Error {
        /// Human-readable reason.
        message: String,
    },
}

/// Lifecycle of one merge-queue entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MergeStepDto {
    /// Waiting for the repo worker.
    Queued,
    /// Building the merge candidate.
    Updating,
    /// Running configured checks on the candidate.
    Checking {
        /// Checks already finished.
        done: u32,
        /// Total checks for this entry.
        total: u32,
        /// In-flight check run, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        run: Option<CommandId>,
    },
    /// Fast-forwarding the target branch.
    Advancing,
    /// Target moved, or nothing to merge.
    Merged {
        /// Candidate commit, or omitted when there was nothing to merge.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        commit: Option<String>,
    },
    /// Task returned to its agent.
    SentBack {
        /// Why the merge was rejected.
        reason: MergeFailureDto,
    },
    /// Waits for retry or cancel.
    Blocked {
        /// Why the entry is blocked.
        reason: MergeFailureDto,
    },
    /// Cancelled; the task stays in Review.
    Cancelled,
}

/// One merge-queue entry on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MergeEntryDto {
    /// Entry id.
    pub id: MergeEntryId,
    /// Owning project.
    pub project: ProjectId,
    /// Task whose checkout is queued.
    pub task: TaskId,
    /// Repository this entry merges into.
    pub repo: RepoId,
    /// Display name of [`Self::repo`].
    pub repo_name: String,
    /// Agent branch being merged.
    pub branch: String,
    /// Target branch that advances on success.
    pub target: String,
    /// Current queue step.
    pub step: MergeStepDto,
    /// Failed advance attempts so far.
    pub attempts: u32,
    /// When the entry joined the queue.
    pub queued_at: UnixMillis,
    /// Last persisted step change.
    pub updated_at: UnixMillis,
}
