//! Hand-in points: what a task handed in for review, and whether it may be approved yet.

use super::agent_worktree::{CheckoutResolution, ResolvedWorktree, resolve_agent_checkouts};
use crate::{AppError, AppResult, BranchReview, Deps};
use kas_domain::{AgentId, HandIn, RepoId, ResumeStatus, Task, TaskId, TaskStatus};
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

/// What may happen to one handed-in checkout.
enum Standing {
    /// Merge the handed-in commit, or nothing when the target already has it.
    Merge,
    /// The same, while the branch also holds work of the agent's next task.
    LaterWork,
    /// Merging could drop, repeat or leave out work: the reason.
    Refused(String),
}

/// Refuses as a whole when any checkout cannot be merged as reviewed, so that nothing moves.
/// Returns the repositories whose branch also holds later work, which stays out.
pub(crate) async fn require_mergeable(
    deps: &Deps,
    task: &Task,
    checkouts: &[ResolvedWorktree],
) -> AppResult<Vec<RepoId>> {
    let mut later = Vec::new();
    let mut refusals = Vec::new();
    for point in task.hand_ins() {
        let Some(paths) = checkouts.iter().find(|item| item.repo_id == point.repo) else {
            continue;
        };
        match standing(deps, task, paths, point).await? {
            Standing::Merge => {}
            Standing::LaterWork => later.push(point.repo),
            Standing::Refused(reason) => refusals.push(reason),
        }
    }
    if refusals.is_empty() {
        return Ok(later);
    }
    Err(AppError::Validation(format!(
        "nothing was merged. {}",
        refusals.join(" ")
    )))
}

/// [`require_mergeable`] for a single checkout, as the merge queue needs it.
pub(crate) async fn require_unchanged(
    deps: &Deps,
    task: &Task,
    paths: &ResolvedWorktree,
    point: &HandIn,
) -> AppResult<()> {
    match standing(deps, task, paths, point).await? {
        Standing::Refused(reason) => Err(AppError::Validation(reason)),
        Standing::Merge | Standing::LaterWork => Ok(()),
    }
}

async fn standing(
    deps: &Deps,
    task: &Task,
    paths: &ResolvedWorktree,
    point: &HandIn,
) -> AppResult<Standing> {
    let target = &paths.default_branch;
    let head = deps
        .workspace
        .unseen_head(&paths.repo, &point.branch, &point.commit, target)
        .await?;
    // Once the agent has moved on, newer commits are the next task's and the handed-in
    // commit stands: the same rule that keeps the point on a second hand-in.
    let next_task = match &head {
        Some(_) => moved_on(deps, task, point).await?,
        None => false,
    };
    if let Some(head) = &head
        && !next_task
    {
        return Ok(Standing::Refused(format!(
            "{}: {} moved after the hand-in: {} was handed in, the branch is now at {}. Ask \
             the agent to complete the task again, or request changes.",
            paths.repo_name,
            point.branch,
            short(&point.commit),
            short(head)
        )));
    }
    let pairs = deps
        .workspace
        .lookalikes(&paths.repo, &point.commit, target)
        .await?;
    if !pairs.is_empty() {
        let named: Vec<String> = pairs
            .iter()
            .map(|(ours, theirs)| format!("{} and {}", short(ours), short(theirs)))
            .collect();
        return Ok(Standing::Refused(format!(
            "{}: {target} seems to have the handed-in work, but the changes differ: {}. Ask \
             the agent to rebase and complete the task again, or close it without a merge \
             (close_without_merge).",
            paths.repo_name,
            named.join(", ")
        )));
    }
    Ok(if next_task {
        Standing::LaterWork
    } else {
        Standing::Merge
    })
}

/// True when the agent has taken up or handed in another task since `point`.
async fn moved_on(deps: &Deps, task: &Task, point: &HandIn) -> AppResult<bool> {
    let others = deps.tasks.list_by_project(task.project_id()).await?;
    Ok(others
        .iter()
        .filter(|other| other.id() != task.id())
        .any(|other| {
            let working = other.assignee() == Some(point.agent)
                && matches!(other.status(), TaskStatus::InProgress);
            let started = other.assignee() == Some(point.agent)
                && other.started_at().is_some_and(|at| at > point.at);
            let handed_in = other
                .hand_ins()
                .iter()
                .any(|theirs| theirs.agent == point.agent && theirs.at > point.at);
            working || started || handed_in
        }))
}

fn short(commit: &str) -> String {
    commit.chars().take(7).collect()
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
            || matches!(other.status(), TaskStatus::Done | TaskStatus::Cancelled)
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
    let all = deps.tasks.list_by_project(task.project_id()).await?;
    for other in &all {
        if other.id() == task.id()
            || *other.status() == TaskStatus::Done
            || other.assignee() != Some(point.agent)
        {
            continue;
        }
        if let Some(cancellation) = other.cancellation() {
            // Its commits stay on the branch until a later hand-in is approved.
            let started_before = other.started_at().is_some_and(|at| at < point.at);
            if started_before && !approved_since(&all, point.agent, cancellation.at) {
                titles.push(format!("{} (cancelled)", other.title().as_str()));
            }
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
            && !landed(deps, other, checkouts).await?
        {
            titles.push(other.title().as_str().to_owned());
        }
    }
    Ok(titles)
}

fn approved_since(tasks: &[Task], agent: AgentId, since: OffsetDateTime) -> bool {
    tasks
        .iter()
        .filter(|task| *task.status() == TaskStatus::Done)
        .any(|task| {
            task.hand_ins()
                .iter()
                .any(|point| point.agent == agent && point.at > since)
        })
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
