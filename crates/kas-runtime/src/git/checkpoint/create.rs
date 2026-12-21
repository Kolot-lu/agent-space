//! Create a checkpoint commit and ref without touching the worktree or branch.

use super::super::cmd::git_with_env;
use super::super::numstat::{diff_numstat, sum_numstat};
use super::refs::{checkpoint_ref, create_ref_only, enforce_cap, highest_number, validate_task};
use super::tree::{checkpoint_identity_env, require_head, write_worktree_tree};
use kas_app::{AppError, AppResult, Checkpoint};
use std::path::Path;

/// Snapshots the worktree under a checkpoint ref for `task`.
///
/// `number`: `None` allocates the next number; `Some(n)` creates only at `n`.
pub(crate) async fn create_checkpoint(
    worktree: &Path,
    task: &str,
    label: &str,
    number: Option<u32>,
) -> AppResult<Checkpoint> {
    validate_task(task)?;
    let head = require_head(worktree).await?;
    let tree = write_worktree_tree(worktree).await?;
    let commit = commit_tree(worktree, &tree, &head, label).await?;
    let number = match number {
        Some(n) => create_fixed_number(worktree, task, &commit, n).await?,
        None => allocate_ref(worktree, task, &commit).await?,
    };
    enforce_cap(worktree, task).await?;
    let (files, added, removed) = stats_vs_previous(worktree, task, number, &head).await?;
    let created_at = committer_unix(worktree, &commit).await?;
    Ok(Checkpoint {
        number,
        label: label.to_owned(),
        created_at,
        commit,
        head,
        files,
        added,
        removed,
    })
}

async fn commit_tree(worktree: &Path, tree: &str, head: &str, label: &str) -> AppResult<String> {
    let identity = checkpoint_identity_env();
    let env: Vec<(&str, &std::ffi::OsStr)> = identity.iter().map(|(k, v)| (*k, *v)).collect();
    let out = git_with_env(
        worktree,
        &["commit-tree", tree, "-p", head, "-m", label],
        &env,
    )
    .await
    .map_err(AppError::from)?;
    let commit = out.trim();
    if commit.is_empty() {
        return Err(AppError::Runtime(
            "git commit-tree returned an empty commit oid".into(),
        ));
    }
    Ok(commit.to_owned())
}

async fn allocate_ref(worktree: &Path, task: &str, commit: &str) -> AppResult<u32> {
    for _ in 0..2 {
        let number = next_number(worktree, task).await?;
        let reference = checkpoint_ref(task, number);
        if create_ref_only(worktree, &reference, commit).await? {
            return Ok(number);
        }
    }
    Err(AppError::Busy(
        "checkpoint ref appeared concurrently; try again".into(),
    ))
}

async fn create_fixed_number(
    worktree: &Path,
    task: &str,
    commit: &str,
    number: u32,
) -> AppResult<u32> {
    if number == 0 {
        return Err(AppError::Validation(
            "checkpoint number must be at least 1".into(),
        ));
    }
    let reference = checkpoint_ref(task, number);
    if !create_ref_only(worktree, &reference, commit).await? {
        return Err(AppError::Conflict(format!(
            "checkpoint `{task}/{number}` already exists"
        )));
    }
    Ok(number)
}

async fn next_number(worktree: &Path, task: &str) -> AppResult<u32> {
    Ok(highest_number(worktree, task)
        .await?
        .saturating_add(1)
        .max(1))
}

async fn stats_vs_previous(
    worktree: &Path,
    task: &str,
    number: u32,
    head: &str,
) -> AppResult<(u32, u32, u32)> {
    let older = if number <= 1 {
        head.to_owned()
    } else {
        let prev = number - 1;
        match super::refs::resolve_number(worktree, task, prev).await {
            Ok(oid) => oid,
            Err(AppError::NotFound { .. }) => head.to_owned(),
            Err(err) => return Err(err),
        }
    };
    let newer_ref = checkpoint_ref(task, number);
    let text = diff_numstat(worktree, &["diff", "--numstat", &older, &newer_ref]).await?;
    Ok(sum_numstat(&text))
}

pub(super) async fn committer_unix(cwd: &Path, commit: &str) -> AppResult<i64> {
    let out = git_with_env(cwd, &["show", "-s", "--format=%ct", commit], &[])
        .await
        .map_err(AppError::from)?;
    out.trim()
        .parse::<i64>()
        .map_err(|_| AppError::Runtime(format!("invalid committer date: {}", out.trim())))
}
