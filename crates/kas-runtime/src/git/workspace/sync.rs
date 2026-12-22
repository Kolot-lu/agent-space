//! Fast-forward sync of an agent worktree onto a target branch.

use crate::git::cmd::git;
use crate::git::helpers::{ahead_behind, porcelain_paths};
use kas_app::{AppError, AppResult, SyncOutcome};
use std::path::Path;

pub(super) async fn sync_worktree_inner(worktree: &Path, target: &str) -> AppResult<SyncOutcome> {
    if !porcelain_paths(worktree, &[]).await?.is_empty() {
        return Ok(SyncOutcome::Dirty);
    }
    let (ahead, behind) = ahead_behind(worktree, target).await?;
    if ahead == 0 && behind == 0 {
        return Ok(SyncOutcome::UpToDate);
    }
    if ahead > 0 && behind > 0 {
        return Ok(SyncOutcome::Diverged { ahead, behind });
    }
    if behind == 0 {
        return Ok(SyncOutcome::UpToDate);
    }
    git(worktree, &["merge", "--ff-only", target])
        .await
        .map_err(AppError::from)?;
    Ok(SyncOutcome::FastForwarded { commits: behind })
}
