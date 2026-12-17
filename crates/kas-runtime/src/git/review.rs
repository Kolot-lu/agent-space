//! Read-only branch review against a target branch.

use super::cmd::{git, git_raw};
use super::helpers::{current_branch, porcelain_paths};
use crate::RuntimeError;
use kas_app::{AppError, AppResult, BranchReview, FileChange};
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
    merge_numstat(
        &mut files_by_path,
        &diff_numstat(
            worktree,
            &["diff", "--numstat", &format!("{target}...{branch}")],
        )
        .await?,
    );
    // Working tree + index vs HEAD (tracked uncommitted); untracked added separately.
    merge_numstat(
        &mut files_by_path,
        &diff_numstat(worktree, &["diff", "--numstat", "HEAD"]).await?,
    );
    add_untracked(&mut files_by_path, worktree).await?;
    let conflicts = merge_tree_conflicts(worktree, target, &branch).await?;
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

async fn count_ahead(worktree: &Path, target: &str, branch: &str) -> AppResult<u32> {
    let range = format!("{target}..{branch}");
    let out = git(worktree, &["rev-list", "--count", &range])
        .await
        .map_err(AppError::from)?;
    out.trim()
        .parse::<u32>()
        .map_err(|_| AppError::Runtime(format!("invalid rev-list count: {}", out.trim())))
}

async fn diff_numstat(cwd: &Path, args: &[&str]) -> AppResult<String> {
    git(cwd, args).await.map_err(AppError::from)
}

fn merge_numstat(into: &mut BTreeMap<String, FileChange>, text: &str) {
    for line in text.lines() {
        let Some(change) = parse_numstat_line(line) else {
            continue;
        };
        into.entry(change.path.clone())
            .and_modify(|existing| {
                existing.added = existing.added.saturating_add(change.added);
                existing.removed = existing.removed.saturating_add(change.removed);
                existing.binary = existing.binary || change.binary;
            })
            .or_insert(change);
    }
}

fn parse_numstat_line(line: &str) -> Option<FileChange> {
    let mut parts = line.splitn(3, '\t');
    let added_raw = parts.next()?;
    let removed_raw = parts.next()?;
    let path = parts.next()?.to_owned();
    if path.is_empty() {
        return None;
    }
    if added_raw == "-" && removed_raw == "-" {
        return Some(FileChange {
            path,
            added: 0,
            removed: 0,
            binary: true,
        });
    }
    let added = added_raw.parse::<u32>().unwrap_or(0);
    let removed = removed_raw.parse::<u32>().unwrap_or(0);
    Some(FileChange {
        path,
        added,
        removed,
        binary: false,
    })
}

async fn add_untracked(into: &mut BTreeMap<String, FileChange>, worktree: &Path) -> AppResult<()> {
    let status = git(
        worktree,
        &["status", "--porcelain", "--untracked-files=normal"],
    )
    .await
    .map_err(AppError::from)?;
    for line in status.lines() {
        if !line.starts_with("?? ") {
            continue;
        }
        let path = line[3..].trim().to_owned();
        if path.is_empty() {
            continue;
        }
        into.entry(path.clone()).or_insert(FileChange {
            path,
            added: 0,
            removed: 0,
            binary: false,
        });
    }
    Ok(())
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
    let result = git_raw(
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
