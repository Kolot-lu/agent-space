//! Review / merge DTOs.

use kas_app::{
    ApproveOutcome as AppApprove, BranchReview as AppBranch, OpenedPr as AppOpenedPr,
    QueuedRepo as AppQueuedRepo, RepoFiles as AppRepoFiles, RepoMerge as AppRepoMerge,
    RepoReview as AppRepoReview, ReviewTarget as AppTarget, TaskReview as AppReview,
};
use kas_protocol::{
    ApproveOutcome, BranchReview, OpenedPrDto, QueuedRepoDto, RepoFiles, RepoId, RepoMerge,
    RepoReview, ReviewTarget, TaskReview,
};

use super::files::file_change;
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
        may_include: (!review.may_include.is_empty()).then(|| review.may_include.clone()),
    }
}

/// Maps an approve outcome to the wire DTO.
#[must_use]
pub(crate) fn approve_outcome(outcome: &AppApprove) -> ApproveOutcome {
    match outcome {
        AppApprove::Done { merges } => ApproveOutcome::Done {
            merges: merges.iter().map(repo_merge).collect(),
        },
        AppApprove::Conflicts { repos } => ApproveOutcome::Conflicts {
            repos: repos.iter().map(repo_files).collect(),
        },
        AppApprove::TargetDirty { repos } => ApproveOutcome::TargetDirty {
            repos: repos.iter().map(repo_files).collect(),
        },
        AppApprove::Partial {
            merged,
            stopped,
            reason,
        } => ApproveOutcome::Partial {
            merged: merged.iter().map(repo_merge).collect(),
            stopped: repo_files(stopped),
            reason: reason.clone(),
        },
        AppApprove::PullRequests { prs, merged } => ApproveOutcome::PullRequests {
            prs: prs.iter().map(opened_pr).collect(),
            merged: merged.iter().map(repo_merge).collect(),
        },
        AppApprove::Queued { repos } => ApproveOutcome::Queued {
            repos: repos.iter().map(queued_repo).collect(),
        },
    }
}

fn review_target(target: &AppTarget) -> ReviewTarget {
    match target {
        AppTarget::NoAssignee => ReviewTarget::NoAssignee,
        AppTarget::InPlace => ReviewTarget::InPlace,
        AppTarget::Worktrees { repos } => ReviewTarget::Worktrees {
            repos: repos.iter().map(repo_review).collect(),
        },
    }
}

fn repo_review(value: &AppRepoReview) -> RepoReview {
    RepoReview {
        repo: RepoId::new(value.repo.to_string()),
        repo_name: value.repo_name.clone(),
        review: branch_review(&value.review),
    }
}

fn opened_pr(value: &AppOpenedPr) -> OpenedPrDto {
    OpenedPrDto {
        repo: RepoId::new(value.repo.to_string()),
        repo_name: value.repo_name.clone(),
        number: value.number,
        url: value.url.clone(),
    }
}

fn repo_merge(value: &AppRepoMerge) -> RepoMerge {
    RepoMerge {
        repo: RepoId::new(value.repo.to_string()),
        repo_name: value.repo_name.clone(),
        commit: value.commit.clone(),
    }
}

fn repo_files(value: &AppRepoFiles) -> RepoFiles {
    RepoFiles {
        repo: RepoId::new(value.repo.to_string()),
        repo_name: value.repo_name.clone(),
        files: value.files.clone(),
    }
}

fn queued_repo(value: &AppQueuedRepo) -> QueuedRepoDto {
    QueuedRepoDto {
        repo: RepoId::new(value.repo.to_string()),
        repo_name: value.repo_name.clone(),
        position: value.position,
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

#[cfg(test)]
mod tests {
    use super::approve_outcome;
    use kas_app::{ApproveOutcome as AppApprove, QueuedRepo};
    use kas_domain::RepoId as DomainRepoId;
    use kas_protocol::ApproveOutcome;
    use uuid::Uuid;

    #[test]
    fn queued_outcome_maps_repos() {
        let repo = DomainRepoId::from_uuid(Uuid::from_u128(2));
        let mapped = approve_outcome(&AppApprove::Queued {
            repos: vec![QueuedRepo {
                repo,
                repo_name: "app".into(),
                position: 2,
            }],
        });
        let ApproveOutcome::Queued { repos } = mapped else {
            panic!("expected queued");
        };
        assert_eq!(repos.len(), 1);
        assert_eq!(repos[0].repo.as_str(), repo.to_string());
        assert_eq!(repos[0].repo_name, "app");
        assert_eq!(repos[0].position, 2);
    }
}
