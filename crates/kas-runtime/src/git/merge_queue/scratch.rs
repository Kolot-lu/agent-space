//! Reusable scratch checkout for merge-queue checks.

use super::super::cmd::{git, git_raw};
use super::super::helpers::{ensure_dir, path_exists};
use kas_app::{AppError, AppResult};
use kas_domain::plain_path;
use std::path::{Component, Path, PathBuf};

/// Checks `commit` out detached in `<zone>/merge/<repo_name>`.
pub(crate) async fn checkout_scratch(
    zone: &Path,
    repo: &Path,
    repo_name: &str,
    commit: &str,
) -> AppResult<PathBuf> {
    ensure_repo_name(repo_name)?;
    let path = zone.join("merge").join(repo_name);
    if path_exists(&path).await? {
        reuse_scratch(repo, &path, commit).await?;
    } else {
        create_scratch(repo, &path, commit).await?;
    }
    Ok(plain_path(&path))
}

fn ensure_repo_name(repo_name: &str) -> AppResult<()> {
    let mut components = Path::new(repo_name).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(name)), None) if name == repo_name => Ok(()),
        _ => Err(AppError::Validation(
            "repo name must be a single safe path component".into(),
        )),
    }
}

async fn create_scratch(repo: &Path, path: &Path, commit: &str) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        ensure_dir(parent).await?;
    }
    let _ = git(repo, &["worktree", "prune"]).await;
    let path_str = path.to_string_lossy();
    git(
        repo,
        &["worktree", "add", "--detach", path_str.as_ref(), commit],
    )
    .await
    .map_err(AppError::from)?;
    Ok(())
}

async fn reuse_scratch(repo: &Path, path: &Path, commit: &str) -> AppResult<()> {
    ensure_scratch_of_repo(repo, path).await?;
    git(path, &["reset", "--hard"])
        .await
        .map_err(AppError::from)?;
    git(path, &["clean", "-fd"]).await.map_err(AppError::from)?;
    git(path, &["checkout", "--detach", commit])
        .await
        .map_err(AppError::from)?;
    Ok(())
}

async fn ensure_scratch_of_repo(repo: &Path, path: &Path) -> AppResult<()> {
    if same_checkout(repo, path).await? || !same_git_common_dir(repo, path).await? {
        return Err(AppError::Validation(
            "scratch path is not a checkout of this repo".into(),
        ));
    }
    Ok(())
}

async fn same_checkout(repo: &Path, path: &Path) -> AppResult<bool> {
    match (
        tokio::fs::canonicalize(repo).await,
        tokio::fs::canonicalize(path).await,
    ) {
        (Ok(left), Ok(right)) => Ok(left == right),
        _ => Ok(repo == path),
    }
}

async fn same_git_common_dir(repo: &Path, path: &Path) -> AppResult<bool> {
    let Some(repo_dir) = git_common_dir(repo).await? else {
        return Ok(false);
    };
    let Some(path_dir) = git_common_dir(path).await? else {
        return Ok(false);
    };
    Ok(repo_dir == path_dir)
}

async fn git_common_dir(cwd: &Path) -> AppResult<Option<PathBuf>> {
    let result = git_raw(cwd, &["rev-parse", "--git-common-dir"], &[])
        .await
        .map_err(AppError::from)?;
    if !result.status_success {
        return Ok(None);
    }
    let raw = result.stdout.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    let dir = PathBuf::from(raw);
    let joined = if dir.is_absolute() {
        dir
    } else {
        cwd.join(dir)
    };
    match tokio::fs::canonicalize(&joined).await {
        Ok(canonical) => Ok(Some(canonical)),
        Err(_) => Ok(Some(joined)),
    }
}
