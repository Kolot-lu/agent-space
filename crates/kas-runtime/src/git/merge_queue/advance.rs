//! Fast-forward the target branch onto a green candidate.

use super::super::cmd::{git, git_raw};
use super::super::helpers::{is_ancestor, porcelain_paths};
use super::super::merge::{checkout_name, rev_parse};
use kas_app::{AdvanceOutcome, AppError, AppResult};
use std::path::Path;

/// Moves `target` from `expected` to `commit` without force.
pub(crate) async fn advance_target(
    repo: &Path,
    target: &str,
    expected: &str,
    commit: &str,
) -> AppResult<AdvanceOutcome> {
    let extra_env = &[];
    let expected_oid = rev_parse(repo, expected, extra_env).await?;
    let commit_oid = rev_parse(repo, commit, extra_env).await?;
    ensure_descends(repo, &expected_oid, &commit_oid).await?;
    if checkout_name(repo, extra_env).await?.as_deref() == Some(target) {
        return advance_checked_out(repo, &expected_oid, &commit_oid).await;
    }
    advance_ref(repo, target, &expected_oid, &commit_oid).await
}

async fn ensure_descends(repo: &Path, expected: &str, commit: &str) -> AppResult<()> {
    if commit == expected || !is_ancestor(repo, expected, commit, &[]).await? {
        return Err(AppError::Validation(
            "commit is not a descendant of expected".into(),
        ));
    }
    Ok(())
}

async fn advance_checked_out(
    repo: &Path,
    expected: &str,
    commit: &str,
) -> AppResult<AdvanceOutcome> {
    let dirty = porcelain_paths(repo, &[]).await?;
    if !dirty.is_empty() {
        return Ok(AdvanceOutcome::TargetDirty { files: dirty });
    }
    let head = rev_parse(repo, "HEAD", &[]).await?;
    if head != expected {
        return Ok(AdvanceOutcome::TargetMoved);
    }
    git(repo, &["merge", "--ff-only", commit])
        .await
        .map_err(AppError::from)?;
    Ok(AdvanceOutcome::Advanced)
}

async fn advance_ref(
    repo: &Path,
    target: &str,
    expected: &str,
    commit: &str,
) -> AppResult<AdvanceOutcome> {
    let ref_name = format!("refs/heads/{target}");
    let update = git_raw(repo, &["update-ref", &ref_name, commit, expected], &[])
        .await
        .map_err(AppError::from)?;
    if update.status_success {
        return Ok(AdvanceOutcome::Advanced);
    }
    let current = rev_parse(repo, target, &[]).await.unwrap_or_default();
    if current != expected {
        return Ok(AdvanceOutcome::TargetMoved);
    }
    Err(AppError::Runtime(format!(
        "git update-ref {ref_name} failed: {}",
        update.stderr
    )))
}
