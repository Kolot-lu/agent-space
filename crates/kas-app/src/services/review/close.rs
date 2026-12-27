//! Closing a reviewed task without merging anything, for work the target already has in
//! another form or does not want.

use super::ReviewService;
use super::types::{RepoMerge, RepoReview, ReviewTarget};
use crate::services::agent_worktree::{CheckoutResolution, resolve_agent_checkouts};
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{Task, TaskId, TaskStatus};

impl ReviewService {
    /// Marks a task in review done without a merge. Each entry says how many commits stay
    /// out of its repository.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] when the task is not in Review or a reviewer is at
    /// work on it, or storage/runtime failures.
    pub async fn close_without_merge(
        &self,
        scope: ProjectScope,
        task_id: TaskId,
    ) -> AppResult<Vec<RepoMerge>> {
        let _decision = self.decisions.lock().await;
        let task = self.load_task(scope, task_id).await?;
        crate::services::task::refuse_cancelled(&task)?;
        if *task.status() != TaskStatus::Review {
            return Err(AppError::Validation(
                "task must be in review to close".into(),
            ));
        }
        self.reviewer_gate(scope, task_id).await?;
        self.cancel_queued_task(task_id).await?;
        let repos = match self.resolve_target(&task).await? {
            ReviewTarget::Worktrees { repos } => repos,
            ReviewTarget::NoAssignee | ReviewTarget::InPlace => Vec::new(),
        };
        let mut closed = Vec::with_capacity(repos.len());
        for repo in repos {
            let commits = self.unmerged_commits(&task, &repo).await?;
            closed.push(RepoMerge {
                repo: repo.repo,
                note: Some(format!(
                    "closed without a merge, {commits} commit(s) of {} stay out of {}",
                    repo.review.branch, repo.review.target
                )),
                repo_name: repo.repo_name,
                commit: None,
            });
        }
        self.finish_done(scope, &task, &closed, None).await?;
        Ok(closed)
    }

    /// Commits of the handed-in branch, newer ones included, that the target does not have.
    async fn unmerged_commits(&self, task: &Task, repo: &RepoReview) -> AppResult<u32> {
        let reviewed = repo.review.commits_ahead;
        let Some(point) = task.hand_in(repo.repo) else {
            return Ok(reviewed);
        };
        let CheckoutResolution::Worktrees { checkouts, .. } =
            resolve_agent_checkouts(&self.deps, task).await?
        else {
            return Ok(reviewed);
        };
        let Some(paths) = checkouts.iter().find(|item| item.repo_id == repo.repo) else {
            return Ok(reviewed);
        };
        let target = &paths.default_branch;
        let workspace = &self.deps.workspace;
        let Some(head) = workspace
            .unseen_head(&paths.repo, &point.branch, &point.commit, target)
            .await?
        else {
            return Ok(reviewed);
        };
        let newest = workspace
            .commit_review(&paths.repo, &point.branch, target, &head)
            .await?;
        Ok(newest.commits_ahead)
    }
}
