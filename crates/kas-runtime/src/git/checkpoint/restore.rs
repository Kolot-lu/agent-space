//! Restore a worktree to a checkpoint (backup is the caller's responsibility).

use super::super::cmd::git;
use super::refs::{parent_of, resolve_number};
use kas_app::{AppError, AppResult};
use std::path::Path;

/// Restores files to the checkpoint tree, then moves branch+index back to the snapshot HEAD
/// so uncommitted work from the snapshot stays uncommitted.
pub(crate) async fn restore_checkpoint(worktree: &Path, task: &str, number: u32) -> AppResult<()> {
    let commit = resolve_number(worktree, task, number).await?;
    let head = parent_of(worktree, &commit).await?;
    git(worktree, &["clean", "-fd"])
        .await
        .map_err(AppError::from)?;
    git(worktree, &["reset", "--hard", &commit])
        .await
        .map_err(AppError::from)?;
    git(worktree, &["reset", "--mixed", &head])
        .await
        .map_err(AppError::from)?;
    Ok(())
}
