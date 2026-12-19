//! Safe handling of an existing checkout path before `git worktree add`.

use crate::RuntimeError;
use crate::git::cmd::git;
use crate::git::helpers::porcelain_paths;
use kas_app::{AppError, AppResult};
use std::path::{Path, PathBuf};

pub(super) enum PathPrep {
    Reuse,
    Add,
}

pub(super) async fn prepare_worktree_path(
    zone: &Path,
    repo: &Path,
    path: &Path,
    branch: &str,
) -> AppResult<PathPrep> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|source| {
            AppError::from(RuntimeError::io(
                format!("create {}", parent.display()),
                source,
            ))
        })?;
    }
    if !path_exists(path).await? {
        let _ = git(repo, &["worktree", "prune"]).await;
        return Ok(PathPrep::Add);
    }
    if let Some(found) = registered_worktree(repo, path).await? {
        return reuse_or_replace(zone, repo, path, branch, found.branch.as_deref()).await;
    }
    clear_unknown_path(zone, path).await?;
    Ok(PathPrep::Add)
}

/// Path where `branch` is currently checked out, if any.
pub(super) async fn branch_checkout_path(repo: &Path, branch: &str) -> Option<PathBuf> {
    list_worktrees(repo)
        .await
        .ok()?
        .into_iter()
        .find_map(|item| (item.branch.as_deref() == Some(branch)).then_some(item.path))
}

async fn reuse_or_replace(
    zone: &Path,
    repo: &Path,
    path: &Path,
    branch: &str,
    current: Option<&str>,
) -> AppResult<PathPrep> {
    if current == Some(branch) {
        return Ok(PathPrep::Reuse);
    }
    refuse_if_dirty(zone, path).await?;
    let path_str = path.to_string_lossy();
    git(repo, &["worktree", "remove", path_str.as_ref()])
        .await
        .map_err(AppError::from)?;
    Ok(PathPrep::Add)
}

async fn refuse_if_dirty(zone: &Path, path: &Path) -> AppResult<()> {
    if porcelain_paths(path, &[]).await?.is_empty() {
        return Ok(());
    }
    Err(AppError::Validation(format!(
        "a previous checkout with uncommitted changes is at {}; commit, release or remove it first",
        zone_relative(zone, path)
    )))
}

async fn clear_unknown_path(zone: &Path, path: &Path) -> AppResult<()> {
    if is_empty_dir(path).await? {
        tokio::fs::remove_dir(path).await.map_err(|source| {
            AppError::from(RuntimeError::io(
                format!("remove empty {}", path.display()),
                source,
            ))
        })?;
        return Ok(());
    }
    Err(AppError::Validation(format!(
        "checkout path {} exists and is not a managed worktree",
        zone_relative(zone, path)
    )))
}

fn zone_relative(zone: &Path, path: &Path) -> String {
    path.strip_prefix(zone).map_or_else(
        |_| path.display().to_string(),
        |rel| rel.to_string_lossy().replace('\\', "/"),
    )
}

struct ListedWorktree {
    path: PathBuf,
    branch: Option<String>,
}

async fn list_worktrees(repo: &Path) -> Result<Vec<ListedWorktree>, RuntimeError> {
    let output = git(repo, &["worktree", "list", "--porcelain"]).await?;
    Ok(parse_worktree_list(&output))
}

fn parse_worktree_list(output: &str) -> Vec<ListedWorktree> {
    let mut items = Vec::new();
    let mut path: Option<PathBuf> = None;
    let mut branch: Option<String> = None;
    for line in output.lines() {
        if let Some(raw) = line.strip_prefix("worktree ") {
            push_listed(&mut items, path.take(), branch.take());
            path = Some(PathBuf::from(raw));
        } else if let Some(raw) = line.strip_prefix("branch refs/heads/") {
            branch = Some(raw.to_owned());
        } else if line.is_empty() {
            push_listed(&mut items, path.take(), branch.take());
        }
    }
    push_listed(&mut items, path, branch);
    items
}

fn push_listed(items: &mut Vec<ListedWorktree>, path: Option<PathBuf>, branch: Option<String>) {
    if let Some(path) = path {
        items.push(ListedWorktree { path, branch });
    }
}

async fn registered_worktree(repo: &Path, path: &Path) -> AppResult<Option<ListedWorktree>> {
    let listed = list_worktrees(repo).await.map_err(AppError::from)?;
    for item in listed {
        if paths_equal(&item.path, path).await {
            return Ok(Some(item));
        }
    }
    Ok(None)
}

async fn paths_equal(left: &Path, right: &Path) -> bool {
    match (
        tokio::fs::canonicalize(left).await,
        tokio::fs::canonicalize(right).await,
    ) {
        (Ok(a), Ok(b)) => a == b,
        _ => left == right,
    }
}

async fn path_exists(path: &Path) -> AppResult<bool> {
    tokio::fs::try_exists(path).await.map_err(|source| {
        AppError::from(RuntimeError::io(format!("stat {}", path.display()), source))
    })
}

async fn is_empty_dir(path: &Path) -> AppResult<bool> {
    let meta = tokio::fs::metadata(path).await.map_err(|source| {
        AppError::from(RuntimeError::io(format!("stat {}", path.display()), source))
    })?;
    if !meta.is_dir() {
        return Ok(false);
    }
    let mut entries = tokio::fs::read_dir(path).await.map_err(|source| {
        AppError::from(RuntimeError::io(format!("read {}", path.display()), source))
    })?;
    Ok(entries
        .next_entry()
        .await
        .map_err(|source| {
            AppError::from(RuntimeError::io(format!("read {}", path.display()), source))
        })?
        .is_none())
}
