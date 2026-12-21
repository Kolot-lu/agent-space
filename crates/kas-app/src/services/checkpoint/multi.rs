//! Shared checkpoint number and per-checkout loops.

use super::super::agent_worktree::ResolvedWorktree;
use super::types::RepoCheckpoints;
use crate::ports::{Checkpoint, FileChange};
use crate::{AppError, AppResult, Deps};
use kas_domain::{Project, RepoId, RepoPath, format_repo_path};

const NEED_WORKTREE: &str = "checkpoints need an agent working in its own worktree";

/// Next shared checkpoint number across every checkout (1 + max existing).
pub(super) async fn next_shared_number(
    deps: &Deps,
    checkouts: &[ResolvedWorktree],
    task: &str,
) -> AppResult<u32> {
    let mut highest = 0_u32;
    for paths in checkouts {
        let list = deps
            .workspace
            .list_checkpoints(&paths.worktree, task)
            .await?;
        for item in &list.items {
            highest = highest.max(item.number);
        }
    }
    Ok(highest.saturating_add(1).max(1))
}

/// Creates the same checkpoint number on every checkout; returns the primary snapshot.
pub(super) async fn create_on_all(
    deps: &Deps,
    checkouts: &[ResolvedWorktree],
    task: &str,
    label: &str,
) -> AppResult<Checkpoint> {
    if checkouts.is_empty() {
        return Err(AppError::Validation(NEED_WORKTREE.into()));
    }
    let number = next_shared_number(deps, checkouts, task).await?;
    let mut primary = None;
    for paths in checkouts {
        let created = deps
            .workspace
            .create_checkpoint(&paths.worktree, task, label, Some(number))
            .await?;
        if primary.is_none() {
            primary = Some(created);
        }
    }
    primary.ok_or_else(|| AppError::Validation(NEED_WORKTREE.into()))
}

/// Lists checkpoints for every checkout (primary first).
pub(super) async fn list_all(
    deps: &Deps,
    checkouts: &[ResolvedWorktree],
    task: &str,
) -> AppResult<Vec<RepoCheckpoints>> {
    let mut repos = Vec::with_capacity(checkouts.len());
    for paths in checkouts {
        let list = deps
            .workspace
            .list_checkpoints(&paths.worktree, task)
            .await?;
        repos.push(RepoCheckpoints {
            repo: paths.repo_id,
            repo_name: paths.repo_name.clone(),
            list,
        });
    }
    Ok(repos)
}

/// Diff of checkpoint `number` across checkouts that have it.
pub(super) async fn diff_all(
    deps: &Deps,
    project: &Project,
    checkouts: &[ResolvedWorktree],
    task: &str,
    number: u32,
) -> AppResult<Vec<FileChange>> {
    let qualify = checkouts.len() > 1;
    let mut files = Vec::new();
    let mut found = false;
    for paths in checkouts {
        let list = deps
            .workspace
            .list_checkpoints(&paths.worktree, task)
            .await?;
        if !list.items.iter().any(|item| item.number == number) {
            continue;
        }
        found = true;
        let mut repo_files = deps
            .workspace
            .checkpoint_diff(&paths.worktree, task, number)
            .await?;
        if qualify {
            for file in &mut repo_files {
                file.path = format_repo_path(
                    project,
                    &RepoPath {
                        repo: paths.repo_id,
                        path: file.path.clone(),
                    },
                );
            }
        }
        files.extend(repo_files);
    }
    if !found {
        return Err(AppError::NotFound {
            entity: "checkpoint",
            id: format!("{task}/{number}"),
        });
    }
    Ok(files)
}

/// Backs up every checkout, then restores those that have `number`.
pub(super) async fn rollback_all(
    deps: &Deps,
    checkouts: &[ResolvedWorktree],
    task: &str,
    number: u32,
    backup_label: &str,
) -> AppResult<(Checkpoint, Vec<String>)> {
    let holders = checkouts_with_number(deps, checkouts, task, number).await?;
    if holders.is_empty() {
        return Err(AppError::NotFound {
            entity: "checkpoint",
            id: format!("{task}/{number}"),
        });
    }
    let backup = create_on_all(deps, checkouts, task, backup_label).await?;
    let mut untouched = Vec::new();
    for paths in checkouts {
        if holders.contains(&paths.repo_id) {
            deps.workspace
                .restore_checkpoint(&paths.worktree, task, number)
                .await?;
        } else {
            untouched.push(paths.repo_name.clone());
        }
    }
    Ok((backup, untouched))
}

async fn checkouts_with_number(
    deps: &Deps,
    checkouts: &[ResolvedWorktree],
    task: &str,
    number: u32,
) -> AppResult<Vec<RepoId>> {
    let mut holders = Vec::new();
    for paths in checkouts {
        let list = deps
            .workspace
            .list_checkpoints(&paths.worktree, task)
            .await?;
        if list.items.iter().any(|item| item.number == number) {
            holders.push(paths.repo_id);
        }
    }
    Ok(holders)
}

/// Label of checkpoint `number` from the first checkout that has it.
pub(super) async fn label_of(
    deps: &Deps,
    checkouts: &[ResolvedWorktree],
    task: &str,
    number: u32,
) -> AppResult<String> {
    for paths in checkouts {
        let list = deps
            .workspace
            .list_checkpoints(&paths.worktree, task)
            .await?;
        if let Some(item) = list.items.iter().find(|item| item.number == number) {
            return Ok(item.label.clone());
        }
    }
    Err(AppError::NotFound {
        entity: "checkpoint",
        id: format!("{task}/{number}"),
    })
}
