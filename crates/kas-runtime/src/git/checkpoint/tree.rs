//! Temp-index snapshot of the worktree tree without touching the real index.

use super::super::cmd::{git, git_with_env};
use kas_app::{AppError, AppResult};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Fixed author/committer so a missing user identity never blocks snapshots.
pub(super) const CHECKPOINT_NAME: &str = "Agent Space";
pub(super) const CHECKPOINT_EMAIL: &str = "checkpoints@agent-space.invalid";

static TEMP_INDEX_SEQ: AtomicU64 = AtomicU64::new(0);

/// Builds a tree oid for the current worktree state (tracked + untracked, not ignored).
///
/// Uses a unique temp index inside the git dir; never writes the real index. The temp
/// index is always deleted, including on error.
pub(super) async fn write_worktree_tree(worktree: &Path) -> AppResult<String> {
    let index_path = temp_index_path(worktree).await?;
    let result = write_worktree_tree_with_index(worktree, &index_path).await;
    let _ = tokio::fs::remove_file(&index_path).await;
    result
}

async fn write_worktree_tree_with_index(worktree: &Path, index_path: &Path) -> AppResult<String> {
    seed_temp_index(worktree, index_path).await?;
    let index_os = index_path.as_os_str();
    let env = [("GIT_INDEX_FILE", index_os)];
    git_with_env(worktree, &["add", "-A"], &env)
        .await
        .map_err(AppError::from)?;
    let tree = git_with_env(worktree, &["write-tree"], &env)
        .await
        .map_err(AppError::from)?;
    let tree = tree.trim();
    if tree.is_empty() {
        return Err(AppError::Runtime(
            "git write-tree returned an empty tree oid".into(),
        ));
    }
    Ok(tree.to_owned())
}

async fn seed_temp_index(worktree: &Path, index_path: &Path) -> AppResult<()> {
    let real_index = real_index_path(worktree).await?;
    if tokio::fs::try_exists(&real_index).await.unwrap_or(false) {
        tokio::fs::copy(&real_index, index_path)
            .await
            .map_err(|source| {
                AppError::Runtime(format!(
                    "copy index {} → {}: {source}",
                    real_index.display(),
                    index_path.display()
                ))
            })?;
        return Ok(());
    }
    let index_os = index_path.as_os_str();
    let env = [("GIT_INDEX_FILE", index_os)];
    git_with_env(worktree, &["read-tree", "HEAD"], &env)
        .await
        .map_err(AppError::from)?;
    Ok(())
}

async fn temp_index_path(worktree: &Path) -> AppResult<PathBuf> {
    let seq = TEMP_INDEX_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = format!("kas-checkpoint-index-{}-{seq}", std::process::id());
    git_path(worktree, &name).await
}

async fn real_index_path(worktree: &Path) -> AppResult<PathBuf> {
    git_path(worktree, "index").await
}

async fn git_path(worktree: &Path, name: &str) -> AppResult<PathBuf> {
    let out = git(worktree, &["rev-parse", "--git-path", name])
        .await
        .map_err(AppError::from)?;
    let path = PathBuf::from(out.trim());
    if path.is_absolute() {
        Ok(path)
    } else {
        Ok(worktree.join(path))
    }
}

/// Env pairs for the fixed checkpoint identity.
pub(super) fn checkpoint_identity_env() -> [(&'static str, &'static OsStr); 4] {
    [
        ("GIT_AUTHOR_NAME", OsStr::new(CHECKPOINT_NAME)),
        ("GIT_AUTHOR_EMAIL", OsStr::new(CHECKPOINT_EMAIL)),
        ("GIT_COMMITTER_NAME", OsStr::new(CHECKPOINT_NAME)),
        ("GIT_COMMITTER_EMAIL", OsStr::new(CHECKPOINT_EMAIL)),
    ]
}

/// Resolves `HEAD` commit; unborn HEAD → Validation.
pub(super) async fn require_head(worktree: &Path) -> AppResult<String> {
    let result = super::super::cmd::git_raw(worktree, &["rev-parse", "--verify", "HEAD"], &[])
        .await
        .map_err(AppError::from)?;
    if !result.status_success {
        return Err(AppError::Validation(
            "cannot checkpoint an unborn HEAD (no commits yet)".into(),
        ));
    }
    let head = result.stdout.trim();
    if head.is_empty() {
        return Err(AppError::Validation(
            "cannot checkpoint an unborn HEAD (no commits yet)".into(),
        ));
    }
    Ok(head.to_owned())
}
