//! Worktree removal and allowed-path guards.

use crate::RuntimeError;
use crate::git::cmd::git_with_env;
use kas_app::{AppError, AppResult, WorktreeRemoval};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

pub(super) async fn ensure_allowed(
    zone: &Path,
    legacy_base: &Path,
    worktree: &Path,
) -> AppResult<()> {
    if is_under(zone.join("worktrees").as_path(), worktree).await?
        || is_under(legacy_base, worktree).await?
    {
        return Ok(());
    }
    Err(AppError::Validation(format!(
        "refusing to remove worktree outside {} or {}: {}",
        zone.join("worktrees").display(),
        legacy_base.display(),
        worktree.display()
    )))
}

async fn is_under(base: &Path, worktree: &Path) -> AppResult<bool> {
    let Ok(base) = tokio::fs::canonicalize(base).await else {
        return Ok(false);
    };
    let candidate = tokio::fs::canonicalize(worktree).await.map_err(|source| {
        AppError::from(RuntimeError::io(
            format!("canonicalize worktree {}", worktree.display()),
            source,
        ))
    })?;
    Ok(candidate.starts_with(&base))
}

/// Safe worktree removal: porcelain status first (locale-independent), then `git worktree remove`
/// without `--force`.
pub(super) async fn remove_worktree_inner(
    worktree: &Path,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<WorktreeRemoval> {
    let status = git_with_env(
        worktree,
        &["status", "--porcelain", "--untracked-files=normal"],
        extra_env,
    )
    .await
    .map_err(AppError::from)?;
    if !status.trim().is_empty() {
        return Ok(WorktreeRemoval::KeptWithChanges);
    }
    let path_str = worktree.to_string_lossy();
    let common = git_with_env(worktree, &["rev-parse", "--git-common-dir"], extra_env)
        .await
        .map_err(AppError::from)?;
    let common = common.trim();
    let git_dir = if Path::new(common).is_absolute() {
        PathBuf::from(common)
    } else {
        worktree.join(common)
    };
    git_with_env(
        &git_dir,
        &["worktree", "remove", path_str.as_ref()],
        extra_env,
    )
    .await
    .map_err(AppError::from)?;
    Ok(WorktreeRemoval::Removed)
}
