//! Handed-in work the target already holds: approve takes it as done, whatever else the
//! agent's branch carries.

use super::agent_worktree::ResolvedWorktree;
use crate::{AppResult, Deps, HeldRule, MissingCommit};
use kas_domain::{HandIn, RepoId, Task};
use std::collections::BTreeMap;

/// How many missing commits a note names before it only counts them.
const NAMED: usize = 5;

/// One repository that needs no merge.
pub(crate) struct HeldRepo {
    /// What approve says instead of a merge commit.
    pub(crate) note: String,
    /// Other commits of the branch that the target really lacks.
    pub(crate) missing: usize,
}

/// Repositories whose own handed-in work of `task` the target already holds.
pub(crate) async fn held_in_target(
    deps: &Deps,
    task: &Task,
    checkouts: &[ResolvedWorktree],
) -> AppResult<BTreeMap<RepoId, HeldRepo>> {
    let mut held = BTreeMap::new();
    if task.hand_ins().is_empty() {
        return Ok(held);
    }
    let others = deps.tasks.list_by_project(task.project_id()).await?;
    for point in task.hand_ins() {
        let Some(paths) = checkouts.iter().find(|item| item.repo_id == point.repo) else {
            continue;
        };
        let target = &paths.default_branch;
        let base = own_base(deps, task, &others, paths, point).await?;
        let Some(work) = deps
            .workspace
            .held_work(&paths.repo, base.as_deref(), &point.commit, target)
            .await?
        else {
            continue;
        };
        let mut note = match work.rule {
            HeldRule::Twins => format!("already in {target}"),
            HeldRule::Content => {
                format!("already in {target}: {target} holds all of it, plus later changes")
            }
        };
        let missing: Vec<MissingCommit> = deps
            .workspace
            .missing_commits(&paths.repo, &point.branch, &point.commit, target)
            .await?
            .unwrap_or_default()
            .into_iter()
            .filter(|item| !work.commits.contains(&item.commit))
            .collect();
        if !missing.is_empty() {
            note = format!("{note}; not in {target}: {}", named(&missing));
        }
        held.insert(
            point.repo,
            HeldRepo {
                note,
                missing: missing.len(),
            },
        );
    }
    Ok(held)
}

/// Where the task's own commits start: the latest earlier hand-in of the same agent that
/// `point` sits on. `None` leaves it to the merge base with the target.
async fn own_base(
    deps: &Deps,
    task: &Task,
    others: &[Task],
    paths: &ResolvedWorktree,
    point: &HandIn,
) -> AppResult<Option<String>> {
    let mut earlier: Vec<&HandIn> = others
        .iter()
        .filter(|other| other.id() != task.id())
        .filter_map(|other| other.hand_in(point.repo))
        .filter(|theirs| {
            theirs.agent == point.agent && theirs.at < point.at && theirs.commit != point.commit
        })
        .collect();
    earlier.sort_by_key(|theirs| std::cmp::Reverse(theirs.at));
    for theirs in earlier {
        if deps
            .workspace
            .is_ancestor(&paths.repo, &theirs.commit, &point.commit)
            .await?
        {
            return Ok(Some(theirs.commit.clone()));
        }
    }
    Ok(None)
}

fn named(missing: &[MissingCommit]) -> String {
    let mut names: Vec<String> = missing
        .iter()
        .take(NAMED)
        .map(|item| {
            let short: String = item.commit.chars().take(7).collect();
            format!("{short} {}", item.subject)
        })
        .collect();
    if missing.len() > NAMED {
        names.push(format!("and {} more", missing.len() - NAMED));
    }
    names.join(", ")
}
