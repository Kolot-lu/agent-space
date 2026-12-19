//! Worktree removal and base-path guards.

use crate::RuntimeError;
use crate::git::cmd::git_with_env;
use kas_app::{AppError, AppResult, WorktreeRemoval};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

pub(super) async fn ensure_under_base(base: &Path, worktree: &Path) -> AppResult<()> {
    let base = tokio::fs::canonicalize(base).await.map_err(|source| {
        AppError::from(RuntimeError::io(
            format!("canonicalize workspace base {}", base.display()),
            source,
        ))
    })?;
    let candidate = tokio::fs::canonicalize(worktree).await.map_err(|source| {
        AppError::from(RuntimeError::io(
            format!("canonicalize worktree {}", worktree.display()),
            source,
        ))
    })?;
    if !candidate.starts_with(&base) {
        return Err(AppError::Validation(format!(
            "refusing to remove worktree outside {}: {}",
            base.display(),
            worktree.display()
        )));
    }
    Ok(())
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
