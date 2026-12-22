//! Merge-queue step and failure types.

use crate::CommandId;
use serde::{Deserialize, Serialize};

/// Why a merge-queue entry stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MergeFailure {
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
    /// Advance lost the race [`super::MAX_ADVANCE_ATTEMPTS`] times.
    TargetMoving,
    /// Port or runtime failure.
    Error {
        /// Human-readable reason.
        message: String,
    },
}

/// Lifecycle of one merge-queue entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MergeStep {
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
        run: Option<CommandId>,
    },
    /// Fast-forwarding the target branch.
    Advancing,
    /// Target moved, or nothing to merge.
    Merged {
        /// Candidate commit, or `None` when there was nothing to merge.
        commit: Option<String>,
    },
    /// Task returned to its agent.
    SentBack {
        /// Why the merge was rejected.
        reason: MergeFailure,
    },
    /// Waits for retry or cancel (target dirty, moving, or error).
    Blocked {
        /// Why the entry is blocked.
        reason: MergeFailure,
    },
    /// Cancelled by the user; the task stays in Review.
    Cancelled,
}

impl MergeStep {
    /// Stable `snake_case` name used in errors and diagnostics.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Updating => "updating",
            Self::Checking { .. } => "checking",
            Self::Advancing => "advancing",
            Self::Merged { .. } => "merged",
            Self::SentBack { .. } => "sent_back",
            Self::Blocked { .. } => "blocked",
            Self::Cancelled => "cancelled",
        }
    }

    /// Whether this step is terminal.
    #[must_use]
    pub const fn is_final(&self) -> bool {
        matches!(
            self,
            Self::Merged { .. } | Self::SentBack { .. } | Self::Cancelled
        )
    }

    /// Whether the worker may still pick this entry up later (`Queued`) or is on it.
    #[must_use]
    pub const fn is_running_step(&self) -> bool {
        matches!(
            self,
            Self::Updating | Self::Checking { .. } | Self::Advancing
        )
    }
}

impl MergeFailure {
    /// Short English reason used in send-back comments and coordinator notes.
    #[must_use]
    pub fn summary(&self) -> String {
        match self {
            Self::Conflicts { files } => format!("conflicts in {}", files.join(", ")),
            Self::CheckFailed { check, .. } => format!("check {check} failed"),
            Self::TargetDirty { files } => format!("target dirty: {}", files.join(", ")),
            Self::TargetMoving => "target kept moving".into(),
            Self::Error { message } => message.clone(),
        }
    }
}
