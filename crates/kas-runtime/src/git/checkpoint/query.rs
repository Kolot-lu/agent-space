//! List, diff and discover checkpoint tasks.

use super::super::cmd::git;
use super::super::numstat::{diff_numstat, merge_numstat, sum_numstat};
use super::create::committer_unix;
use super::refs::{
    highest_number, list_ref_numbers, list_task_ids, parent_of, resolve_number, validate_task,
};
use super::tree::{require_head, write_worktree_tree};
use kas_app::{AppError, AppResult, Checkpoint, CheckpointList, FileChange};
use std::collections::BTreeMap;
use std::path::Path;

/// Lists checkpoints for `task` (newest first) with stats and `current`.
pub(crate) async fn list_checkpoints(worktree: &Path, task: &str) -> AppResult<CheckpointList> {
    validate_task(task)?;
    let numbers = list_ref_numbers(worktree, task).await?;
    let mut items = Vec::with_capacity(numbers.len());
    let mut previous_oid = String::new();
    for (idx, number) in numbers.iter().copied().enumerate() {
        let commit = resolve_number(worktree, task, number).await?;
        let head = parent_of(worktree, &commit).await?;
        let label = subject_of(worktree, &commit).await?;
        let created_at = committer_unix(worktree, &commit).await?;
        let older = if idx == 0 {
            head.clone()
        } else {
            previous_oid.clone()
        };
        let text = diff_numstat(worktree, &["diff", "--numstat", &older, &commit]).await?;
        let (files, added, removed) = sum_numstat(&text);
        items.push(Checkpoint {
            number,
            label,
            created_at,
            commit: commit.clone(),
            head,
            files,
            added,
            removed,
        });
        previous_oid = commit;
    }
    items.reverse();
    let current = find_current(worktree, &items).await?;
    Ok(CheckpointList { items, current })
}

async fn find_current(worktree: &Path, items: &[Checkpoint]) -> AppResult<Option<u32>> {
    if items.is_empty() {
        return Ok(None);
    }
    let Ok(head) = require_head(worktree).await else {
        return Ok(None);
    };
    let Ok(tree) = write_worktree_tree(worktree).await else {
        return Ok(None);
    };
    for item in items {
        if item.head != head {
            continue;
        }
        let item_tree = tree_of(worktree, &item.commit).await?;
        if item_tree == tree {
            return Ok(Some(item.number));
        }
    }
    Ok(None)
}

/// Diff of checkpoint `number` against the current worktree state.
pub(crate) async fn checkpoint_diff(
    worktree: &Path,
    task: &str,
    number: u32,
) -> AppResult<Vec<FileChange>> {
    let commit = resolve_number(worktree, task, number).await?;
    let current_tree = write_worktree_tree(worktree).await?;
    let mut files_by_path = BTreeMap::new();
    merge_numstat(
        &mut files_by_path,
        &diff_numstat(worktree, &["diff", "--numstat", &commit, &current_tree]).await?,
    );
    Ok(files_by_path.into_values().collect())
}

/// Tasks with checkpoint refs in `repo`, paired with newest `created_at`.
pub(crate) async fn checkpoint_tasks(repo: &Path) -> AppResult<Vec<(String, i64)>> {
    let tasks = list_task_ids(repo).await?;
    let mut out = Vec::with_capacity(tasks.len());
    for task in tasks {
        let number = highest_number(repo, &task).await?;
        if number == 0 {
            continue;
        }
        let commit = resolve_number(repo, &task, number).await?;
        let created_at = committer_unix(repo, &commit).await?;
        out.push((task, created_at));
    }
    Ok(out)
}

async fn subject_of(cwd: &Path, commit: &str) -> AppResult<String> {
    let out = git(cwd, &["show", "-s", "--format=%s", commit])
        .await
        .map_err(AppError::from)?;
    Ok(out.trim().to_owned())
}

async fn tree_of(cwd: &Path, commit: &str) -> AppResult<String> {
    let out = git(cwd, &["rev-parse", &format!("{commit}^{{tree}}")])
        .await
        .map_err(AppError::from)?;
    let tree = out.trim();
    if tree.is_empty() {
        return Err(AppError::Runtime(format!("empty tree for commit {commit}")));
    }
    Ok(tree.to_owned())
}
