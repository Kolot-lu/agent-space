//! Checkpoint ref naming, listing and deletion.

use super::super::cmd::{git, git_raw};
use kas_app::{AppError, AppResult};
use std::path::Path;

/// Parent commit of a checkpoint (the branch HEAD at snapshot time).
pub(super) async fn parent_of(cwd: &Path, commit: &str) -> AppResult<String> {
    let out = git(cwd, &["rev-parse", &format!("{commit}^")])
        .await
        .map_err(AppError::from)?;
    let parent = out.trim();
    if parent.is_empty() {
        return Err(AppError::Runtime(format!(
            "checkpoint {commit} has no parent"
        )));
    }
    Ok(parent.to_owned())
}

const REF_PREFIX: &str = "refs/agent-space/checkpoints";
const MAX_KEEP: u32 = 50;

/// Validates the opaque task id component used in refs.
pub(super) fn validate_task(task: &str) -> AppResult<()> {
    if task.is_empty() || !task.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(AppError::Validation(
            "checkpoint task id must match [A-Za-z0-9-]+".into(),
        ));
    }
    Ok(())
}

/// Full ref for `task` / `number`.
pub(super) fn checkpoint_ref(task: &str, number: u32) -> String {
    format!("{REF_PREFIX}/{task}/{number}")
}

/// Highest checkpoint number for `task`, or `0` when none exist.
pub(super) async fn highest_number(cwd: &Path, task: &str) -> AppResult<u32> {
    let refs = list_ref_numbers(cwd, task).await?;
    Ok(refs.last().copied().unwrap_or(0))
}

/// Checkpoint numbers for `task`, ascending.
pub(super) async fn list_ref_numbers(cwd: &Path, task: &str) -> AppResult<Vec<u32>> {
    validate_task(task)?;
    let pattern = format!("{REF_PREFIX}/{task}/");
    let out = git(
        cwd,
        &[
            "for-each-ref",
            "--format=%(refname)",
            "--sort=refname",
            &format!("{pattern}*"),
        ],
    )
    .await
    .map_err(AppError::from)?;
    let mut numbers = Vec::new();
    for line in out.lines() {
        let name = line.trim();
        let Some(suffix) = name.strip_prefix(&pattern) else {
            continue;
        };
        if let Ok(n) = suffix.parse::<u32>() {
            numbers.push(n);
        }
    }
    numbers.sort_unstable();
    numbers.dedup();
    Ok(numbers)
}

/// Resolves the commit oid for a checkpoint ref, or `NotFound`.
pub(super) async fn resolve_number(cwd: &Path, task: &str, number: u32) -> AppResult<String> {
    validate_task(task)?;
    let reference = checkpoint_ref(task, number);
    let result = git_raw(cwd, &["rev-parse", "--verify", &reference], &[])
        .await
        .map_err(AppError::from)?;
    if !result.status_success {
        return Err(AppError::NotFound {
            entity: "checkpoint",
            id: format!("{task}/{number}"),
        });
    }
    let oid = result.stdout.trim();
    if oid.is_empty() {
        return Err(AppError::NotFound {
            entity: "checkpoint",
            id: format!("{task}/{number}"),
        });
    }
    Ok(oid.to_owned())
}

/// Creates the ref only when it does not exist (`update-ref` with empty old value).
pub(super) async fn create_ref_only(cwd: &Path, reference: &str, commit: &str) -> AppResult<bool> {
    let result = git_raw(cwd, &["update-ref", reference, commit, ""], &[])
        .await
        .map_err(AppError::from)?;
    Ok(result.status_success)
}

/// Deletes oldest checkpoints beyond `keep_newest`; returns how many were deleted.
pub(crate) async fn delete_checkpoints(
    repo: &Path,
    task: &str,
    keep_newest: u32,
) -> AppResult<u32> {
    validate_task(task)?;
    let numbers = list_ref_numbers(repo, task).await?;
    if numbers.len() <= keep_newest as usize {
        return Ok(0);
    }
    let drop_count = numbers.len() - keep_newest as usize;
    let mut deleted = 0_u32;
    for number in numbers.into_iter().take(drop_count) {
        let reference = checkpoint_ref(task, number);
        git(repo, &["update-ref", "-d", &reference])
            .await
            .map_err(AppError::from)?;
        deleted = deleted.saturating_add(1);
    }
    Ok(deleted)
}

/// Caps a task at [`MAX_KEEP`] checkpoints (deletes oldest).
pub(super) async fn enforce_cap(cwd: &Path, task: &str) -> AppResult<()> {
    let _ = delete_checkpoints(cwd, task, MAX_KEEP).await?;
    Ok(())
}

/// All task ids that still have checkpoint refs under `repo`.
pub(super) async fn list_task_ids(repo: &Path) -> AppResult<Vec<String>> {
    let out = git(
        repo,
        &[
            "for-each-ref",
            "--format=%(refname)",
            "--sort=refname",
            &format!("{REF_PREFIX}/*"),
        ],
    )
    .await
    .map_err(AppError::from)?;
    let mut tasks = Vec::new();
    let needle = format!("{REF_PREFIX}/");
    for line in out.lines() {
        let name = line.trim();
        let Some(rest) = name.strip_prefix(&needle) else {
            continue;
        };
        let Some((task, _)) = rest.split_once('/') else {
            continue;
        };
        if !task.is_empty() && !tasks.iter().any(|existing| existing == task) {
            tasks.push(task.to_owned());
        }
    }
    Ok(tasks)
}
