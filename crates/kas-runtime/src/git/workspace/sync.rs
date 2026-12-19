//! Fast-forward sync of an agent worktree onto a target branch.

use crate::git::cmd::git;
use crate::git::helpers::porcelain_paths;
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

async fn ahead_behind(worktree: &Path, target: &str) -> AppResult<(u32, u32)> {
    let range = format!("HEAD...{target}");
    let output = git(
        worktree,
        &["rev-list", "--left-right", "--count", range.as_str()],
    )
    .await
    .map_err(AppError::from)?;
    parse_ahead_behind(&output)
}

fn parse_ahead_behind(output: &str) -> AppResult<(u32, u32)> {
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
