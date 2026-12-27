//! Build a merge commit of an agent branch onto the current target without moving refs.

use super::super::helpers::{current_branch, is_ancestor};
use super::super::merge::{commit_merge_tree, commit_worktree_if_dirty, merge_parents};
use super::super::review::merge_tree_result;
use kas_app::{AppResult, CandidateOutcome};
use std::path::Path;

/// Builds a candidate merge commit; leaves every ref except a possible agent commit untouched.
pub(crate) async fn merge_candidate(
    repo: &Path,
    worktree: &Path,
    target: &str,
    message: &str,
) -> AppResult<CandidateOutcome> {
    let extra_env = &[];
    let branch = current_branch(worktree, extra_env).await?;
    let committed = commit_worktree_if_dirty(worktree, message, extra_env).await?;
    if is_ancestor(worktree, &branch, target, extra_env).await? && !committed {
        return Ok(CandidateOutcome::NothingToMerge);
    }
    match merge_tree_result(worktree, target, &branch).await? {
        Ok(tree) => ready_candidate(repo, worktree, target, &branch, message, &tree).await,
        Err(files) => Ok(CandidateOutcome::Conflicts { files }),
    }
}

pub(crate) async fn ready_candidate(
    repo: &Path,
    worktree: &Path,
    target: &str,
    branch: &str,
    message: &str,
    tree: &str,
) -> AppResult<CandidateOutcome> {
    let extra_env = &[];
    let parents = merge_parents(repo, worktree, target, branch, tree, message, extra_env).await?;
    let commit = commit_merge_tree(worktree, &parents, extra_env).await?;
    Ok(CandidateOutcome::Ready {
        commit,
        target_head: parents.target_tip,
    })
}
