//! Detached read-only snapshots of a repo at its default branch head.

use super::GitWorkspace;
use super::leftover::{clear_unknown_path, registered_worktree};
use crate::git::cmd::git;
use crate::git::helpers::{SNAPSHOT_SUFFIX, ensure_dir, path_exists, porcelain_paths};
use kas_app::{AppError, AppResult, SnapshotCheckout};
use kas_domain::{AgentName, plain_path};
use std::path::{Path, PathBuf};

pub(super) async fn create_snapshot_inner(
    zone: &Path,
    agent: &AgentName,
    repo: &Path,
    branch: &str,
) -> AppResult<SnapshotCheckout> {
    let path = snapshot_path(zone, agent, repo)?;
    let head = resolve_head(repo, branch).await?;
    if let Some(parent) = path.parent() {
        ensure_dir(parent).await?;
    }
    let mut kept_dirty = false;
    if path_exists(&path).await? {
        if registered_worktree(repo, &path).await?.is_some() {
            kept_dirty = refresh(&path, &head).await?;
        } else {
            clear_unknown_path(zone, &path).await?;
            add_detached(repo, &path, &head).await?;
        }
    } else {
        let _ = git(repo, &["worktree", "prune"]).await;
        add_detached(repo, &path, &head).await?;
    }
    Ok(SnapshotCheckout {
        path: plain_path(&path),
        kept_dirty,
    })
}

fn snapshot_path(zone: &Path, agent: &AgentName, repo: &Path) -> AppResult<PathBuf> {
    let base = GitWorkspace::zone_worktree_path(zone, agent, repo).map_err(AppError::from)?;
    let mut name = base.file_name().unwrap_or_default().to_os_string();
    name.push(SNAPSHOT_SUFFIX);
    Ok(base.with_file_name(name))
}

async fn resolve_head(repo: &Path, branch: &str) -> AppResult<String> {
    let spec = format!("{branch}^{{commit}}");
    let head = git(repo, &["rev-parse", "--verify", "--quiet", &spec])
        .await
        .map_err(|_| AppError::Validation(format!("unknown default branch `{branch}`")))?;
    Ok(head.trim().to_owned())
}

async fn add_detached(repo: &Path, path: &Path, head: &str) -> AppResult<()> {
    let path_str = path.to_string_lossy();
    git(
        repo,
        &["worktree", "add", "--detach", path_str.as_ref(), head],
    )
    .await
    .map_err(AppError::from)?;
    Ok(())
}

/// Moves a clean snapshot to `head`. Returns `true` when it is dirty and was left alone.
async fn refresh(path: &Path, head: &str) -> AppResult<bool> {
    if !porcelain_paths(path, &[]).await?.is_empty() {
        return Ok(true);
    }
    git(path, &["checkout", "--detach", head])
        .await
        .map_err(AppError::from)?;
    Ok(false)
}
