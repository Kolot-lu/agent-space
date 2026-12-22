//! Dirty file count and ahead/behind versus the last-fetched upstream.

use super::cmd::git;
use super::helpers::{ahead_behind, porcelain_paths};
use kas_app::{AppError, AppResult, RepoGitStatus};
use std::path::Path;

/// Status of `repo` without contacting the remote.
pub(crate) async fn repo_status(repo: &Path) -> AppResult<RepoGitStatus> {
    let dirty_files = u32::try_from(porcelain_paths(repo, &[]).await?.len()).unwrap_or(u32::MAX);
    let (ahead, behind) = upstream_counts(repo).await.unwrap_or_default();
    Ok(RepoGitStatus {
        dirty_files,
        ahead,
        behind,
    })
}

async fn upstream_counts(repo: &Path) -> AppResult<(u32, u32)> {
    let upstream = git(
        repo,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    )
    .await
    .map_err(AppError::from)?;
    let upstream = upstream.trim();
    if upstream.is_empty() {
        return Ok((0, 0));
    }
    ahead_behind(repo, upstream).await
}
