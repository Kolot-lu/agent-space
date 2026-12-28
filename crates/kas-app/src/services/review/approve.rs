//! Multi-checkout approve pre-check and merge loop.

use super::notes::{approve_note, merge_message};
use super::types::{ApproveOutcome, RepoFiles, RepoMerge, RepoReview, ReviewTarget};
use crate::services::agent_worktree::{ResolvedWorktree, require_checkouts};
use crate::services::forge::ForgeApproval;
use crate::services::held::HeldRepo;
use crate::{AppError, AppResult, Deps, MergeOutcome};
use kas_domain::{RepoId, Task};
use std::collections::BTreeMap;

const WORKSPACE_CHANGED: &str = "workspace changed, reload the review";

/// Runs approve for the resolved review target (merge when needed).
pub(super) async fn approve_target(
    review: &super::service::ReviewService,
    task: &Task,
    target: ReviewTarget,
) -> AppResult<ApproveOutcome> {
    match target {
        ReviewTarget::NoAssignee | ReviewTarget::InPlace => {
            Ok(ApproveOutcome::Done { merges: Vec::new() })
        }
        ReviewTarget::Worktrees { repos } => approve_worktrees(review, task, &repos).await,
    }
}

async fn approve_worktrees(
    review_svc: &super::service::ReviewService,
    task: &Task,
    repos: &[RepoReview],
) -> AppResult<ApproveOutcome> {
    let deps = &review_svc.deps;
    let checkouts = require_checkouts(deps, task, "assignee has no worktree to merge").await?;
    let pairs = match_by_repo(repos, &checkouts)?;
    // A queued task is the queue's to finish.
    let held = if review_svc.queued(task).await? {
        BTreeMap::new()
    } else {
        crate::services::held::held_in_target(deps, task, &checkouts).await?
    };
    // Held repositories are not merged, so what guards a merge does not apply to them.
    let open: Vec<Pair<'_>> = pairs
        .iter()
        .filter(|(review, _)| !held.contains_key(&review.repo))
        .copied()
        .collect();
    if open.is_empty() && !held.is_empty() {
        return Ok(match merge_pairs(deps, task, &pairs, &[], &held).await? {
            Merged::All(merges) => ApproveOutcome::Done { merges },
            Merged::Stopped(outcome) => outcome,
        });
    }
    let open_checkouts: Vec<ResolvedWorktree> =
        open.iter().map(|(_, paths)| (*paths).clone()).collect();
    let exempt = review_svc.fixed_tasks(task).await?;
    crate::services::hand_in::require_turn(deps, task, &checkouts, &exempt).await?;
    let later = crate::services::hand_in::require_mergeable(deps, task, &open_checkouts).await?;
    if let Some(refusal) = precheck_refusal(deps, &open).await? {
        return Ok(refusal);
    }
    match review_svc.forge_approval(task, &open).await? {
        ForgeApproval::NotApplicable => {}
        ForgeApproval::Stop(outcome) => return Ok(outcome),
        ForgeApproval::FixPushed => return Ok(ApproveOutcome::Done { merges: Vec::new() }),
        ForgeApproval::Opened { prs, local } => {
            let rest: Vec<Pair<'_>> = pairs
                .iter()
                .filter(|(review, _)| {
                    local.contains(&review.repo) || held.contains_key(&review.repo)
                })
                .copied()
                .collect();
            return Ok(match merge_pairs(deps, task, &rest, &later, &held).await? {
                // Nothing to publish anywhere: no forge is going to finish this task.
                Merged::All(merges) if prs.is_empty() => ApproveOutcome::Done { merges },
                Merged::All(merged) => ApproveOutcome::PullRequests { prs, merged },
                Merged::Stopped(outcome) => outcome,
            });
        }
    }
    let open_reviews: Vec<RepoReview> = repos
        .iter()
        .filter(|review| !held.contains_key(&review.repo))
        .cloned()
        .collect();
    if let Some(queued) = review_svc.try_enqueue(task, &open_reviews).await? {
        return Ok(queued);
    }
    Ok(
        match merge_pairs(deps, task, &pairs, &later, &held).await? {
            Merged::All(merges) => ApproveOutcome::Done { merges },
            Merged::Stopped(outcome) => outcome,
        },
    )
}

type Pair<'a> = (&'a RepoReview, &'a ResolvedWorktree);

enum Merged {
    All(Vec<RepoMerge>),
    Stopped(ApproveOutcome),
}

/// Merges each checkout into its target; stops at the first conflict or dirty target.
/// `later` names the checkouts whose branch also holds newer work; `held` those whose work
/// the target already has.
async fn merge_pairs(
    deps: &Deps,
    task: &Task,
    pairs: &[Pair<'_>],
    later: &[RepoId],
    held: &BTreeMap<RepoId, HeldRepo>,
) -> AppResult<Merged> {
    let mut merges = Vec::with_capacity(pairs.len());
    for (review, paths) in pairs.iter().copied() {
        if let Some(repo) = held.get(&review.repo) {
            merges.push(repo_merge(review, None, Some(repo.note.clone())));
            continue;
        }
        let message = merge_message(task.title().as_str(), &review.review.branch);
        let target = &review.review.target;
        let attempt = match task.hand_in(paths.repo_id) {
            Some(point) => {
                deps.workspace
                    .merge_commit(&paths.repo, &point.commit, target, &message)
                    .await
            }
            None => {
                deps.workspace
                    .merge_branch(&paths.repo, &paths.worktree, target, &message)
                    .await
            }
        };
        let outcome = match attempt {
            Ok(outcome) => outcome,
            Err(err) if !merges.is_empty() => {
                return Ok(Merged::Stopped(partial_stop(
                    merges,
                    review,
                    Vec::new(),
                    &err.to_string(),
                )));
            }
            Err(err) => return Err(err),
        };
        match outcome {
            MergeOutcome::Merged { commit } => {
                let note = later
                    .contains(&review.repo)
                    .then(|| later_note(&review.review.branch));
                merges.push(repo_merge(review, Some(commit), note));
            }
            MergeOutcome::NothingToMerge => {
                let note = task.hand_in(paths.repo_id).map(|_| {
                    let already = format!("already in {target}");
                    if later.contains(&review.repo) {
                        format!("{already}; {}", later_note(&review.review.branch))
                    } else {
                        already
                    }
                });
                merges.push(repo_merge(review, None, note));
            }
            MergeOutcome::Conflicts { files } => {
                return Ok(Merged::Stopped(partial_stop(
                    merges,
                    review,
                    files,
                    "conflicts",
                )));
            }
            MergeOutcome::TargetDirty { files } => {
                return Ok(Merged::Stopped(partial_stop(
                    merges,
                    review,
                    files,
                    "target dirty",
                )));
            }
        }
    }
    Ok(Merged::All(merges))
}

/// Pairs each review entry with its checkout by `repo_id` (review order preserved).
fn match_by_repo<'a>(
    repos: &'a [RepoReview],
    checkouts: &'a [ResolvedWorktree],
) -> AppResult<Vec<(&'a RepoReview, &'a ResolvedWorktree)>> {
    if repos.len() != checkouts.len() {
        return Err(AppError::Validation(WORKSPACE_CHANGED.into()));
    }
    let mut pairs = Vec::with_capacity(repos.len());
    for review in repos {
        let Some(paths) = checkouts.iter().find(|item| item.repo_id == review.repo) else {
            return Err(AppError::Validation(WORKSPACE_CHANGED.into()));
        };
        pairs.push((review, paths));
    }
    for checkout in checkouts {
        if !repos.iter().any(|review| review.repo == checkout.repo_id) {
            return Err(AppError::Validation(WORKSPACE_CHANGED.into()));
        }
    }
    Ok(pairs)
}

fn later_note(branch: &str) -> String {
    format!("later commits of {branch} stay out")
}

fn repo_merge(review: &RepoReview, commit: Option<String>, note: Option<String>) -> RepoMerge {
    RepoMerge {
        repo: review.repo,
        repo_name: review.repo_name.clone(),
        commit,
        note,
    }
}

fn partial_stop(
    merged: Vec<RepoMerge>,
    review: &RepoReview,
    files: Vec<String>,
    reason: &str,
) -> ApproveOutcome {
    ApproveOutcome::Partial {
        merged,
        stopped: RepoFiles {
            repo: review.repo,
            repo_name: review.repo_name.clone(),
            files,
        },
        reason: reason.into(),
    }
}

async fn precheck_refusal(
    deps: &Deps,
    pairs: &[(&RepoReview, &ResolvedWorktree)],
) -> AppResult<Option<ApproveOutcome>> {
    let mut conflicts = Vec::new();
    let mut dirty = Vec::new();
    for (review, paths) in pairs {
        if !review.review.conflicts.is_empty() {
            conflicts.push(repo_files(review, review.review.conflicts.clone()));
        }
        // A checkout with nothing to merge does not care what the target holds.
        if review.review.commits_ahead == 0 && review.review.uncommitted_files == 0 {
            continue;
        }
        let dirty_files = deps
            .workspace
            .target_dirty(&paths.repo, &review.review.target)
            .await?;
        if !dirty_files.is_empty() {
            dirty.push(repo_files(review, dirty_files));
        }
    }
    if !conflicts.is_empty() {
        return Ok(Some(ApproveOutcome::Conflicts { repos: conflicts }));
    }
    if !dirty.is_empty() {
        return Ok(Some(ApproveOutcome::TargetDirty { repos: dirty }));
    }
    Ok(None)
}

fn repo_files(review: &RepoReview, files: Vec<String>) -> RepoFiles {
    RepoFiles {
        repo: review.repo,
        repo_name: review.repo_name.clone(),
        files,
    }
}

/// Coordinator note body after a successful approve.
///
/// `branch_target` is the default branch for the sole checkout (one-repo note identity).
pub(crate) fn done_note(title: &str, merges: &[RepoMerge], branch_target: Option<&str>) -> String {
    let single_commit = merges
        .first()
        .and_then(|merge| merge.commit.as_deref())
        .filter(|_| merges.len() == 1);
    if let [only] = merges
        && only.commit.is_none()
        && let Some(note) = &only.note
    {
        return format!("{title}: approved; {note}.");
    }
    match (merges.len(), single_commit, branch_target) {
        (1, Some(commit), Some(target)) => approve_note(title, Some(target), Some(commit)),
        (0, _, _) | (1, None, _) => approve_note(title, None, None),
        _ => {
            let parts: Vec<String> = merges
                .iter()
                .map(|merge| match &merge.commit {
                    Some(commit) => {
                        format!("{} ({})", merge.repo_name, super::notes::short_sha(commit))
                    }
                    None => format!(
                        "{} ({})",
                        merge.repo_name,
                        merge.note.as_deref().unwrap_or("nothing to merge")
                    ),
                })
                .collect();
            let how = if merges.iter().any(|merge| merge.commit.is_some()) {
                "approved and merged"
            } else {
                "approved"
            };
            format!("{title}: {how}: {}.", parts.join(", "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::BranchReview;
    use kas_domain::{AgentId, RepoId};
    use std::path::PathBuf;
    use uuid::Uuid;

    fn rid(n: u128) -> RepoId {
        RepoId::from_uuid(Uuid::from_u128(n))
    }

    fn pair(repo: u128, name: &'static str) -> (RepoReview, ResolvedWorktree) {
        let id = rid(repo);
        let review = RepoReview {
            repo: id,
            repo_name: name.into(),
            review: BranchReview {
                branch: format!("kas/{name}"),
                target: "main".into(),
                commits_ahead: 1,
                files: Vec::new(),
                uncommitted_files: 0,
                conflicts: Vec::new(),
            },
        };
        let checkout = ResolvedWorktree {
            agent_id: AgentId::from_uuid(Uuid::nil()),
            worktree: PathBuf::from(format!("/wt/{name}")),
            repo: PathBuf::from(format!("/repo/{name}")),
            repo_id: id,
            repo_name: name.into(),
            default_branch: "main".into(),
        };
        (review, checkout)
    }

    #[test]
    fn match_pairs_by_repo_id_not_position() {
        let (a, ca) = pair(2, "app");
        let (b, cb) = pair(3, "web");
        let reviews = [a, b];
        let checkouts = [cb, ca];
        let pairs = match_by_repo(&reviews, &checkouts).expect("pairs");
        assert_eq!(pairs[0].1.repo_id, rid(2));
        assert_eq!(pairs[1].1.repo_id, rid(3));
    }

    #[test]
    fn match_rejects_when_sets_differ() {
        let (a, ca) = pair(2, "app");
        let (b, _) = pair(3, "web");
        let reviews = [a, b];
        let checkouts = [ca];
        let err = match_by_repo(&reviews, &checkouts).expect_err("mismatch");
        assert!(matches!(err, AppError::Validation(msg) if msg == WORKSPACE_CHANGED));
    }
}
