//! Hand-in points: what a task handed in for review, and whether it may be approved yet.

use super::agent_worktree::{CheckoutResolution, ResolvedWorktree, resolve_agent_checkouts};
use crate::{AppError, AppResult, BranchReview, Deps};
use kas_domain::{HandIn, ResumeStatus, Task, TaskId, TaskStatus};
use time::OffsetDateTime;

/// Commits what the assignee has in each checkout, records it on `task` and keeps the commit
/// alive. Does nothing for an assignee without a worktree. The caller saves the task.
pub(crate) async fn record(deps: &Deps, task: &mut Task) -> AppResult<()> {
    let CheckoutResolution::Worktrees {
        agent_id,
        checkouts,
    } = resolve_agent_checkouts(deps, task).await?
    else {
        return Ok(());
    };
    let message = task.title().as_str().to_owned();
    let mut points = Vec::with_capacity(checkouts.len());
    for checkout in checkouts {
        let head = deps
            .workspace
            .record_hand_in(&checkout.worktree, &message)
            .await?;
        deps.workspace
            .keep_commit(&checkout.repo, &task.id().to_string(), &head.commit)
            .await?;
        let now = deps.clock.now();
        let first_at = task
            .hand_in(checkout.repo_id)
            .filter(|old| old.agent == agent_id)
            .map_or(now, |old| old.first_at);
        points.push(HandIn {
            repo: checkout.repo_id,
            agent: agent_id,
            branch: head.branch,
            commit: head.commit,
            at: now,
            first_at,
        });
    }
    task.set_hand_ins(points);
    Ok(())
}

/// Removes the refs that kept the handed-in commits of a finished or deleted task.
pub(crate) async fn release(deps: &Deps, task: &Task) {
    if task.hand_ins().is_empty() {
        return;
    }
    let project = match deps.projects.get(task.project_id()).await {
        Ok(Some(project)) => project,
        Ok(None) => return,
        Err(err) => {
            tracing::warn!(%err, "hand-in ref cleanup: project lookup failed");
            return;
        }
    };
    let id = task.id().to_string();
    for point in task.hand_ins() {
        let Some(repo) = project.repos().iter().find(|repo| repo.id() == point.repo) else {
            continue;
        };
        if let Err(err) = deps.workspace.release_commit(repo.path(), &id).await {
            tracing::warn!(%err, "hand-in ref cleanup failed");
        }
    }
}

/// Review of one checkout: up to the handed-in commit, or the whole branch for a task stored
/// without one.
pub(crate) async fn review_checkout(
    deps: &Deps,
    task: &Task,
    paths: &ResolvedWorktree,
) -> AppResult<BranchReview> {
    if let Some(point) = task.hand_in(paths.repo_id) {
        let exists = deps
            .workspace
            .commit_exists(&paths.repo, &point.commit)
            .await?;
        if exists {
            return deps
                .workspace
                .commit_review(
                    &paths.repo,
                    &point.branch,
                    &paths.default_branch,
                    &point.commit,
                )
                .await;
        }
        // A finished task has no ref any more; its commit may be long gone.
        if *task.status() != TaskStatus::Done {
            return Err(missing(point));
        }
    }
    deps.workspace
        .branch_review(&paths.repo, &paths.worktree, &paths.default_branch)
        .await
}

/// Refuses when the handed-in commit is gone from the repository.
pub(crate) async fn require_present(
    deps: &Deps,
    paths: &ResolvedWorktree,
    point: &HandIn,
) -> AppResult<()> {
    if deps
        .workspace
        .commit_exists(&paths.repo, &point.commit)
        .await?
    {
        return Ok(());
    }
    Err(missing(point))
}

fn missing(point: &HandIn) -> AppError {
    AppError::Validation(format!(
        "the commit handed in from {} is missing; ask the agent to hand the task in again",
        point.branch
    ))
}

/// Refuses to approve `task` while an earlier task of the same agent is not approved.
/// `exempt` names tasks whose work this one is meant to continue (the pull request it fixes).
pub(crate) async fn require_turn(
    deps: &Deps,
    task: &Task,
    checkouts: &[ResolvedWorktree],
    exempt: &[TaskId],
) -> AppResult<()> {
    let Some(point) = task.hand_ins().first() else {
        return Ok(());
    };
    let mine = (point.first_at, task.id());
    let current = (point.at, task.id());
    for other in deps.tasks.list_by_project(task.project_id()).await? {
        if other.id() == task.id()
            || *other.status() == TaskStatus::Done
            || exempt.contains(&other.id())
        {
            continue;
        }
        let Some(theirs) = other.hand_ins().first() else {
            continue;
        };
        if theirs.agent != point.agent {
            continue;
        }
        let first = (theirs.first_at, other.id());
        let ahead = if in_review(&other) {
            first < mine
        } else {
            first < current
        };
        if ahead && !landed(deps, &other, checkouts).await? {
            return Err(AppError::Validation(format!(
                "approve \"{}\" first: it was handed in earlier by the same agent and is not \
                 approved yet",
                other.title().as_str()
            )));
        }
    }
    Ok(())
}

/// Titles of the agent's other unapproved tasks whose work may be part of `task`'s diff.
pub(crate) async fn may_include(
    deps: &Deps,
    task: &Task,
    checkouts: &[ResolvedWorktree],
) -> AppResult<Vec<String>> {
    let Some(point) = task.hand_ins().first() else {
        return Ok(Vec::new());
    };
    if *task.status() == TaskStatus::Done {
        return Ok(Vec::new());
    }
    let current = (point.at, task.id());
    let mut titles = Vec::new();
    for other in deps.tasks.list_by_project(task.project_id()).await? {
        if other.id() == task.id()
            || *other.status() == TaskStatus::Done
            || other.assignee() != Some(point.agent)
        {
            continue;
        }
        let since: Option<OffsetDateTime> = other
            .hand_ins()
            .first()
            .map(|theirs| theirs.first_at)
            .or_else(|| {
                matches!(other.status(), TaskStatus::InProgress)
                    .then(|| other.started_at())
                    .flatten()
            });
        if since.is_some_and(|at| (at, other.id()) < current)
            && !landed(deps, &other, checkouts).await?
        {
            titles.push(other.title().as_str().to_owned());
        }
    }
    Ok(titles)
}

/// In review, also while blocked from there; any other open task with a point was sent back.
fn in_review(task: &Task) -> bool {
    matches!(
        task.status(),
        TaskStatus::Review
            | TaskStatus::Blocked {
                resume_to: ResumeStatus::Review
            }
    )
}

/// True when everything `task` handed in is already in the target branches.
async fn landed(deps: &Deps, task: &Task, checkouts: &[ResolvedWorktree]) -> AppResult<bool> {
    if task.hand_ins().is_empty() {
        return Ok(false);
    }
    for point in task.hand_ins() {
        let Some(paths) = checkouts.iter().find(|item| item.repo_id == point.repo) else {
            continue;
        };
        if !deps
            .workspace
            .is_ancestor(&paths.repo, &point.commit, &paths.default_branch)
            .await?
        {
            return Ok(false);
        }
    }
    Ok(true)
}
