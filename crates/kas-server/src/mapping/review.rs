//! Review / merge DTOs.

use kas_app::{
    ApproveOutcome as AppApprove, BranchReview as AppBranch, FileChange as AppFile,
    ReviewTarget as AppTarget, TaskReview as AppReview,
};
use kas_protocol::{ApproveOutcome, BranchReview, FileChange, RepoId, ReviewTarget, TaskReview};

use super::task;

/// Maps an application task review to the wire DTO.
#[must_use]
pub(crate) fn task_review(review: &AppReview) -> TaskReview {
    TaskReview {
        task: task::task(&review.task),
        agent: review
            .agent
            .map(|id| kas_protocol::AgentId::new(id.to_string())),
        target: review_target(&review.target),
    }
}

/// Maps an approve outcome to the wire DTO.
#[must_use]
pub(crate) fn approve_outcome(outcome: &AppApprove) -> ApproveOutcome {
    match outcome {
        AppApprove::Done { merge } => ApproveOutcome::Done {
            merge: merge.clone(),
        },
        AppApprove::Conflicts { files } => ApproveOutcome::Conflicts {
            files: files.clone(),
        },
        AppApprove::TargetDirty { files } => ApproveOutcome::TargetDirty {
            files: files.clone(),
        },
    }
}

fn review_target(target: &AppTarget) -> ReviewTarget {
    match target {
        AppTarget::NoAssignee => ReviewTarget::NoAssignee,
        AppTarget::InPlace => ReviewTarget::InPlace,
        AppTarget::Worktree {
            repo,
            repo_name,
            review,
        } => ReviewTarget::Worktree {
            repo: RepoId::new(repo.to_string()),
            repo_name: repo_name.clone(),
            review: branch_review(review),
        },
    }
}

fn branch_review(review: &AppBranch) -> BranchReview {
    BranchReview {
        branch: review.branch.clone(),
        target: review.target.clone(),
        commits_ahead: review.commits_ahead,
        files: review.files.iter().map(file_change).collect(),
        uncommitted_files: review.uncommitted_files,
        conflicts: review.conflicts.clone(),
    }
}

fn file_change(change: &AppFile) -> FileChange {
    FileChange {
        path: change.path.clone(),
        added: change.added,
        removed: change.removed,
        binary: change.binary,
    }
}
