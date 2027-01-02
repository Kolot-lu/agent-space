//! Closing a reviewed task without merging anything, for work the target already has in
//! another form or does not want.

use super::ReviewService;
use super::types::{RepoMerge, RepoReview, ReviewTarget};
use crate::services::agent_worktree::{
    CheckoutResolution, ResolvedWorktree, resolve_agent_checkouts,
};
use crate::services::held::held_in_target;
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
        let checkouts = match resolve_agent_checkouts(&self.deps, &task).await? {
            CheckoutResolution::Worktrees { checkouts, .. } => checkouts,
            _ => Vec::new(),
        };
        let held = held_in_target(&self.deps, &task, &checkouts).await?;
        let mut closed = Vec::with_capacity(repos.len());
        for repo in repos {
            let commits = match held.get(&repo.repo) {
                Some(held) => u32::try_from(held.missing).unwrap_or(u32::MAX),
                None => self.unmerged_commits(&task, &repo, &checkouts).await?,
            };
            closed.push(RepoMerge {
                repo: repo.repo,
                note: Some(closed_note(commits, &repo)),
                repo_name: repo.repo_name,
                commit: None,
            });
        }
        self.finish_done(scope, &task, &closed, None).await?;
        Ok(closed)
    }

    /// Commits of the handed-in branch, newer ones included, that the target does not have:
    /// by patch where the workspace can tell, so that picked commits are not counted.
    async fn unmerged_commits(
        &self,
        task: &Task,
        repo: &RepoReview,
        checkouts: &[ResolvedWorktree],
    ) -> AppResult<u32> {
        let reviewed = repo.review.commits_ahead;
        let Some(point) = task.hand_in(repo.repo) else {
            return Ok(reviewed);
        };
        let Some(paths) = checkouts.iter().find(|item| item.repo_id == repo.repo) else {
            return Ok(reviewed);
        };
        let target = &paths.default_branch;
        let workspace = &self.deps.workspace;
        if let Some(missing) = workspace
            .missing_commits(&paths.repo, &point.branch, &point.commit, target)
            .await?
        {
            return Ok(u32::try_from(missing.len()).unwrap_or(u32::MAX));
        }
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

/// What closing without a merge left out: nothing when the target already has the work.
fn closed_note(commits: u32, repo: &RepoReview) -> String {
    if commits == 0 {
        return format!(
            "closed without a merge: all of its work is already in {}",
            repo.review.target
        );
    }
    format!(
        "closed without a merge, {commits} commit(s) of {} stay out of {}",
        repo.review.branch, repo.review.target
    )
}
