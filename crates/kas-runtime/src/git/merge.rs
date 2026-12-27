//! Safe merge of an agent branch into the repository default branch.

use super::cmd::git_with_env;
use super::helpers::{current_branch, ensure_identity, is_ancestor, porcelain_paths};
use super::review::merge_tree_result;
use kas_app::{AppError, AppResult, MergeOutcome};
use std::ffi::OsStr;
use std::path::Path;

/// Dirty paths when `target` is checked out in `repo`; empty otherwise.
pub(super) async fn target_dirty(repo: &Path, target: &str) -> AppResult<Vec<String>> {
    target_dirty_inner(repo, target, &[]).await
}

async fn target_dirty_inner(
    repo: &Path,
    target: &str,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<Vec<String>> {
    if checkout_name(repo, extra_env).await?.as_deref() != Some(target) {
        return Ok(Vec::new());
    }
    porcelain_paths(repo, extra_env).await
}

/// Merges the worktree's branch into `target` without force/rebase/push/delete.
pub(super) async fn merge_branch(
    repo: &Path,
    worktree: &Path,
    target: &str,
    message: &str,
) -> AppResult<MergeOutcome> {
    merge_branch_inner(repo, worktree, target, message, &[]).await
}

pub(super) async fn merge_branch_inner(
    repo: &Path,
    worktree: &Path,
    target: &str,
    message: &str,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<MergeOutcome> {
    let branch = current_branch(worktree, extra_env).await?;
    let committed = commit_worktree_if_dirty(worktree, message, extra_env).await?;
    if is_ancestor(worktree, &branch, target, extra_env).await? && !committed {
        return Ok(MergeOutcome::NothingToMerge);
    }
    match merge_tree_result(worktree, target, &branch).await? {
        Ok(tree) => merge_clean(repo, worktree, target, &branch, message, &tree, extra_env).await,
        Err(files) => Ok(MergeOutcome::Conflicts { files }),
    }
}

pub(super) async fn commit_worktree_if_dirty(
    worktree: &Path,
    message: &str,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<bool> {
    let dirty = porcelain_paths(worktree, extra_env).await?;
    if dirty.is_empty() {
        return Ok(false);
    }
    ensure_identity(worktree, extra_env).await?;
    git_with_env(worktree, &["add", "-A"], extra_env)
        .await
        .map_err(AppError::from)?;
    git_with_env(worktree, &["commit", "-m", message], extra_env)
        .await
        .map_err(AppError::from)?;
    Ok(true)
}

pub(super) async fn merge_clean(
    repo: &Path,
    worktree: &Path,
    target: &str,
    branch: &str,
    message: &str,
    tree: &str,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<MergeOutcome> {
    if checkout_name(repo, extra_env).await?.as_deref() == Some(target) {
        return merge_into_checked_out(repo, branch, message, target, extra_env).await;
    }
    let parents =
        merge_parents(worktree, worktree, target, branch, tree, message, extra_env).await?;
    commit_merge_ref(repo, worktree, &parents, extra_env).await
}

pub(super) async fn checkout_name(
    repo: &Path,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<Option<String>> {
    let result = super::cmd::git_raw(repo, &["symbolic-ref", "--short", "HEAD"], extra_env)
        .await
        .map_err(AppError::from)?;
    if !result.status_success {
        return Ok(None);
    }
    let name = result.stdout.trim();
    Ok((!name.is_empty()).then(|| name.to_owned()))
}

async fn merge_into_checked_out(
    repo: &Path,
    branch: &str,
    message: &str,
    target: &str,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<MergeOutcome> {
    let dirty = target_dirty_inner(repo, target, extra_env).await?;
    if !dirty.is_empty() {
        return Ok(MergeOutcome::TargetDirty { files: dirty });
    }
    git_with_env(
        repo,
        &["merge", "--no-ff", "--no-edit", "-m", message, branch],
        extra_env,
    )
    .await
    .map_err(AppError::from)?;
    let commit = git_with_env(repo, &["rev-parse", "HEAD"], extra_env)
        .await
        .map_err(AppError::from)?;
    Ok(MergeOutcome::Merged {
        commit: commit.trim().to_owned(),
    })
}

pub(super) async fn merge_parents(
    target_cwd: &Path,
    branch_cwd: &Path,
    target: &str,
    branch: &str,
    tree: &str,
    message: &str,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<MergeParents> {
    Ok(MergeParents {
        target_tip: rev_parse(target_cwd, target, extra_env).await?,
        branch_tip: rev_parse(branch_cwd, branch, extra_env).await?,
        tree: tree.to_owned(),
        message: message.to_owned(),
        target: target.to_owned(),
    })
}

pub(super) struct MergeParents {
    pub(super) target_tip: String,
    pub(super) branch_tip: String,
    pub(super) tree: String,
    pub(super) message: String,
    pub(super) target: String,
}

async fn commit_merge_ref(
    repo: &Path,
    worktree: &Path,
    parents: &MergeParents,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<MergeOutcome> {
    let new = commit_merge_tree(worktree, parents, extra_env).await?;
    let ref_name = format!("refs/heads/{}", parents.target);
    let update = super::cmd::git_raw(
        repo,
        &["update-ref", &ref_name, &new, &parents.target_tip],
        extra_env,
    )
    .await
    .map_err(AppError::from)?;
    if !update.status_success {
        return Err(AppError::Busy("target branch moved, try again".into()));
    }
    Ok(MergeOutcome::Merged { commit: new })
}

/// Creates a merge commit object; does not update any ref.
pub(super) async fn commit_merge_tree(
    cwd: &Path,
    parents: &MergeParents,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<String> {
    let new = git_with_env(
        cwd,
        &[
            "commit-tree",
            &parents.tree,
            "-p",
            &parents.target_tip,
            "-p",
            &parents.branch_tip,
            "-m",
            &parents.message,
        ],
        extra_env,
    )
    .await
    .map_err(AppError::from)?;
    Ok(new.trim().to_owned())
}

pub(super) async fn rev_parse(
    cwd: &Path,
    rev: &str,
    extra_env: &[(&str, &OsStr)],
) -> AppResult<String> {
    let out = git_with_env(cwd, &["rev-parse", rev], extra_env)
        .await
        .map_err(AppError::from)?;
    Ok(out.trim().to_owned())
}
