//! Shared git helpers for review and merge.

use super::cmd::{git, git_raw, git_with_env};
use crate::RuntimeError;
use kas_app::{AppError, AppResult};
use std::ffi::OsStr;
use std::path::Path;

/// Directory suffix of a detached read-only snapshot worktree (`<repo dir>.ro`).
pub(crate) const SNAPSHOT_SUFFIX: &str = ".ro";

/// Current branch name of a worktree (`rev-parse --abbrev-ref HEAD`).
pub(crate) async fn current_branch(cwd: &Path, extra_env: &[(&str, &OsStr)]) -> AppResult<String> {
    let name = git_with_env(cwd, &["rev-parse", "--abbrev-ref", "HEAD"], extra_env)
        .await
        .map_err(AppError::from)?;
    let name = name.trim();
    if name.is_empty() || name == "HEAD" {
        return Err(AppError::Runtime(
            "agent worktree is not on a named branch".into(),
        ));
    }
    Ok(name.to_owned())
}

/// Requires `user.name` and `user.email` (same validation text as first commit).
pub(super) async fn ensure_identity(cwd: &Path, extra_env: &[(&str, &OsStr)]) -> AppResult<()> {
    let has_name = git_with_env(cwd, &["config", "--get", "user.name"], extra_env)
        .await
        .is_ok_and(|value| !value.trim().is_empty());
    let has_email = git_with_env(cwd, &["config", "--get", "user.email"], extra_env)
        .await
        .is_ok_and(|value| !value.trim().is_empty());
    if !has_name || !has_email {
        return Err(AppError::Validation(
            "git user.name and user.email are not set; configure them before creating the first commit"
                .into(),
        ));
    }
    Ok(())
}

/// Paths from `git status --porcelain` (tracked + untracked, not ignored).
pub(crate) async fn porcelain_paths(
    cwd: &Path,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<Vec<String>> {
    let status = git_with_env(
        cwd,
        &["status", "--porcelain", "--untracked-files=normal"],
        extra_env,
    )
    .await
    .map_err(AppError::from)?;
    Ok(status
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            if line.len() >= 3 {
                line[3..].trim().to_owned()
            } else {
                line.to_owned()
            }
        })
        .collect())
}

/// Whether `git merge-base --is-ancestor tip base` succeeds.
pub(crate) async fn is_ancestor(
    cwd: &Path,
    tip: &str,
    base: &str,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<bool> {
    let result = git_raw(cwd, &["merge-base", "--is-ancestor", tip, base], extra_env)
        .await
        .map_err(AppError::from)?;
    Ok(result.status_success)
}

/// Whether `path` exists.
pub(crate) async fn path_exists(path: &Path) -> AppResult<bool> {
    match tokio::fs::try_exists(path).await {
        Ok(exists) => Ok(exists),
        Err(source) => Err(AppError::from(RuntimeError::io(
            format!("stat {}", path.display()),
            source,
        ))),
    }
}

/// Creates `path` and parents when missing.
pub(crate) async fn ensure_dir(path: &Path) -> AppResult<()> {
    match tokio::fs::create_dir_all(path).await {
        Ok(()) => Ok(()),
        Err(source) => Err(AppError::Runtime(format!(
            "could not create {}: {source}",
            path.display()
        ))),
    }
}

/// Commits `HEAD` is ahead of and behind `rev` (`rev-list --left-right --count`).
pub(crate) async fn ahead_behind(cwd: &Path, rev: &str) -> AppResult<(u32, u32)> {
    let range = format!("HEAD...{rev}");
    let output = git(
        cwd,
        &["rev-list", "--left-right", "--count", range.as_str()],
    )
    .await
    .map_err(AppError::from)?;
    let mut parts = output.split_whitespace();
    let ahead = parse_count(parts.next(), "ahead")?;
    let behind = parse_count(parts.next(), "behind")?;
    Ok((ahead, behind))
}

fn parse_count(value: Option<&str>, label: &str) -> AppResult<u32> {
    let Some(raw) = value else {
        return Err(AppError::Runtime(format!(
            "git rev-list did not print {label} count"
        )));
    };
    raw.parse().map_err(|_| {
        AppError::Runtime(format!("git rev-list {label} count is not a number: {raw}"))
    })
}
