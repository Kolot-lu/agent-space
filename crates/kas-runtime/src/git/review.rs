//! Read-only branch review against a target branch.

use super::cmd::git;
use super::helpers::{current_branch, porcelain_paths};
use super::numstat::{add_untracked, diff_numstat, merge_numstat};
use crate::RuntimeError;
use kas_app::{AppError, AppResult, BranchReview};
use std::collections::BTreeMap;
use std::path::Path;

/// Builds a [`BranchReview`] for the worktree's current branch vs `target`.
pub(super) async fn branch_review(
    _repo: &Path,
    worktree: &Path,
    target: &str,
) -> AppResult<BranchReview> {
    let branch = current_branch(worktree, &[]).await?;
    let commits_ahead = count_ahead(worktree, target, &branch).await?;
    let mut files_by_path = BTreeMap::new();
    // Commits that the target holds under another hash change nothing there: what they
    // changed is not listed either.
    if commits_ahead > 0 {
        merge_numstat(
            &mut files_by_path,
            &diff_numstat(
                worktree,
                &["diff", "--numstat", &format!("{target}...{branch}")],
            )
            .await?,
        );
    }
    // Working tree + index vs HEAD (tracked uncommitted); untracked added separately.
    merge_numstat(
        &mut files_by_path,
        &diff_numstat(worktree, &["diff", "--numstat", "HEAD"]).await?,
    );
    add_untracked(&mut files_by_path, worktree).await?;
    let conflicts = if commits_ahead > 0 {
        merge_tree_conflicts(worktree, target, &branch).await?
    } else {
        Vec::new()
    };
    let uncommitted_files = u32::try_from(porcelain_paths(worktree, &[]).await?.len())
        .map_err(|_| AppError::Runtime("too many dirty paths".into()))?;
    Ok(BranchReview {
        branch,
        target: target.to_owned(),
        commits_ahead,
        files: files_by_path.into_values().collect(),
        uncommitted_files,
        conflicts,
    })
}

/// Commits of `branch` that `target` does not have: by patch, so that a commit picked or
/// rebased into `target` under another hash is not counted. Merge commits carry changes of
/// their own that patches do not show, so each of them counts.
pub(super) async fn count_ahead(worktree: &Path, target: &str, branch: &str) -> AppResult<u32> {
    let range = format!("{target}..{branch}");
    let merges = git(worktree, &["rev-list", "--count", "--merges", &range])
        .await
        .map_err(AppError::from)?;
    let merges = merges
        .trim()
        .parse::<u32>()
        .map_err(|_| AppError::Runtime(format!("invalid rev-list count: {}", merges.trim())))?;
    let cherry = git(worktree, &["cherry", target, branch])
        .await
        .map_err(AppError::from)?;
    let unmatched = cherry.lines().filter(|line| line.starts_with('+')).count();
    Ok(merges.saturating_add(u32::try_from(unmatched).unwrap_or(u32::MAX)))
}

/// Runs `git merge-tree --write-tree --name-only` and returns conflicted paths.
pub(super) async fn merge_tree_conflicts(
    cwd: &Path,
    target: &str,
    branch: &str,
) -> AppResult<Vec<String>> {
    match merge_tree_result(cwd, target, branch).await? {
        Ok(_) => Ok(Vec::new()),
        Err(files) => Ok(files),
    }
}

/// Parses conflict paths from `merge-tree --write-tree --name-only` stdout (exit 1).
pub(super) fn parse_merge_tree_conflicts(stdout: &str) -> Vec<String> {
    let mut conflicts = Vec::new();
    let mut lines = stdout.lines();
    // First line is the (possibly conflicted) tree oid when present.
    let _ = lines.next();
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if trimmed.contains(' ') || trimmed.starts_with("Auto-merging") {
            break;
        }
        conflicts.push(trimmed.to_owned());
    }
    conflicts
}

/// Returns the merge-tree OID when the merge is clean, or conflict paths.
pub(super) async fn merge_tree_result(
    cwd: &Path,
    target: &str,
    branch: &str,
) -> AppResult<Result<String, Vec<String>>> {
    let result = super::cmd::git_raw(
        cwd,
        &["merge-tree", "--write-tree", "--name-only", target, branch],
        &[],
    )
    .await
    .map_err(AppError::from)?;
    let oid = result.stdout.lines().next().unwrap_or("").trim().to_owned();
    if result.status_success {
        if oid.is_empty() {
            return Err(AppError::Runtime(
                "git merge-tree returned an empty tree oid".into(),
            ));
        }
        return Ok(Ok(oid));
    }
    if result.code != Some(1) {
        return Err(AppError::from(RuntimeError::message(format!(
            "git merge-tree --write-tree failed: {}",
            result.stderr
        ))));
    }
    Ok(Err(parse_merge_tree_conflicts(&result.stdout)))
}
