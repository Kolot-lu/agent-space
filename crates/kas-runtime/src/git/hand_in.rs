//! Work on a recorded hand-in commit. Everything but the recording runs in the repository,
//! so the agent's worktree is never touched.

use super::cmd::{git, git_raw};
use super::helpers::{current_branch, ensure_identity};
use super::landed::landed;
use super::merge::{commit_worktree_if_dirty, merge_clean, rev_parse};
use super::merge_queue::ready_candidate;
use super::numstat::{diff_numstat, merge_numstat};
use super::review::{count_ahead, merge_tree_conflicts, merge_tree_result};
use kas_app::{AppError, AppResult, BranchReview, CandidateOutcome, HandInHead, MergeOutcome};
use std::collections::BTreeMap;
use std::path::Path;

pub(super) async fn record_hand_in(worktree: &Path, message: &str) -> AppResult<HandInHead> {
    let branch = current_branch(worktree, &[]).await?;
    commit_worktree_if_dirty(worktree, message, &[]).await?;
    let commit = rev_parse(worktree, "HEAD", &[]).await?;
    Ok(HandInHead { branch, commit })
}

pub(super) async fn keep_commit(repo: &Path, task: &str, commit: &str) -> AppResult<()> {
    git(repo, &["update-ref", &ref_name(task)?, commit]).await?;
    Ok(())
}

pub(super) async fn release_commit(repo: &Path, task: &str) -> AppResult<()> {
    git(repo, &["update-ref", "-d", &ref_name(task)?]).await?;
    Ok(())
}

pub(super) async fn commit_exists(repo: &Path, commit: &str) -> AppResult<bool> {
    let spec = format!("{commit}^{{commit}}");
    let result = git_raw(repo, &["cat-file", "-e", &spec], &[]).await?;
    Ok(result.status_success)
}

fn ref_name(task: &str) -> AppResult<String> {
    let plain = !task.is_empty() && task.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !plain {
        return Err(AppError::Validation(format!("invalid task id `{task}`")));
    }
    Ok(format!("refs/kas/hand-in/{task}"))
}

pub(super) async fn commit_review(
    repo: &Path,
    branch: &str,
    target: &str,
    commit: &str,
) -> AppResult<BranchReview> {
    let mut review = BranchReview {
        branch: branch.to_owned(),
        target: target.to_owned(),
        commits_ahead: 0,
        files: Vec::new(),
        uncommitted_files: 0,
        conflicts: Vec::new(),
    };
    if landed(repo, commit, target).await? {
        return Ok(review);
    }
    let mut files = BTreeMap::new();
    merge_numstat(
        &mut files,
        &diff_numstat(
            repo,
            &["diff", "--numstat", &format!("{target}...{commit}")],
        )
        .await?,
    );
    review.commits_ahead = count_ahead(repo, target, commit).await?;
    review.files = files.into_values().collect();
    review.conflicts = merge_tree_conflicts(repo, target, commit).await?;
    Ok(review)
}

pub(super) async fn merge_commit(
    repo: &Path,
    commit: &str,
    target: &str,
    message: &str,
) -> AppResult<MergeOutcome> {
    if landed(repo, commit, target).await? {
        return Ok(MergeOutcome::NothingToMerge);
    }
    match merge_tree_result(repo, target, commit).await? {
        Ok(tree) => {
            ensure_identity(repo, &[]).await?;
            merge_clean(repo, repo, target, commit, message, &tree, &[]).await
        }
        Err(files) => Ok(MergeOutcome::Conflicts { files }),
    }
}

pub(super) async fn candidate_commit(
    repo: &Path,
    commit: &str,
    target: &str,
    message: &str,
) -> AppResult<CandidateOutcome> {
    if landed(repo, commit, target).await? {
        return Ok(CandidateOutcome::NothingToMerge);
    }
    match merge_tree_result(repo, target, commit).await? {
        Ok(tree) => {
            ensure_identity(repo, &[]).await?;
            ready_candidate(repo, repo, target, commit, message, &tree).await
        }
        Err(files) => Ok(CandidateOutcome::Conflicts { files }),
    }
}
