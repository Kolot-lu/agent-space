//! What a checkout holds that its default branch does not: nothing here is ever changed.

use super::cmd::{git, git_raw};
use super::helpers::{path_exists, porcelain_paths};
use kas_app::{AppError, AppResult, UnsavedWork};
use std::path::Path;

pub(super) async fn unsaved_work(
    checkout: &Path,
    default_branch: Option<&str>,
) -> AppResult<UnsavedWork> {
    if !path_exists(checkout).await? {
        return Ok(UnsavedWork::default());
    }
    // Without its own `.git`, git would answer for a repository above the folder.
    if !path_exists(&checkout.join(".git")).await? {
        return if is_empty_dir(checkout).await {
            Ok(UnsavedWork::default())
        } else {
            Err(AppError::Runtime("the folder is not a git checkout".into()))
        };
    }
    let files = porcelain_paths(checkout, &[]).await?;
    let mut work = UnsavedWork {
        branch: branch(checkout).await?,
        file_count: count(files.len()),
        files: files.into_iter().take(UnsavedWork::LISTED).collect(),
        ..UnsavedWork::default()
    };
    if succeeds(checkout, &["rev-parse", "--verify", "--quiet", "HEAD"]).await? {
        let commits = own_commits(checkout, default_branch).await?;
        work.commit_count = count(commits.len());
        work.commits = describe(checkout, &commits).await?;
    }
    Ok(work)
}

async fn is_empty_dir(path: &Path) -> bool {
    match tokio::fs::read_dir(path).await {
        Ok(mut entries) => matches!(entries.next_entry().await, Ok(None)),
        Err(_) => false,
    }
}

async fn branch(checkout: &Path) -> AppResult<Option<String>> {
    let name = git_raw(
        checkout,
        &["symbolic-ref", "--quiet", "--short", "HEAD"],
        &[],
    )
    .await?;
    Ok(name.status_success.then(|| name.stdout.trim().to_owned()))
}

async fn succeeds(checkout: &Path, args: &[&str]) -> AppResult<bool> {
    Ok(git_raw(checkout, args, &[]).await?.status_success)
}

async fn lines(checkout: &Path, args: &[&str]) -> AppResult<Vec<String>> {
    let out = git(checkout, args).await.map_err(AppError::from)?;
    Ok(out.lines().map(str::to_owned).collect())
}

/// Ids of the commits that would be only here.
async fn own_commits(checkout: &Path, default_branch: Option<&str>) -> AppResult<Vec<String>> {
    let Some(branch) = default_branch else {
        let args = ["rev-list", "HEAD", "--not", "--branches", "--remotes"];
        return lines(checkout, &args).await;
    };
    let target = format!("refs/heads/{branch}");
    let spec = format!("{target}^{{commit}}");
    if !succeeds(checkout, &["rev-parse", "--verify", "--quiet", &spec]).await? {
        return lines(checkout, &["rev-list", "HEAD"]).await;
    }
    let range = format!("{target}..HEAD");
    let Ok(compared) = lines(checkout, &["cherry", &target, "HEAD"]).await else {
        return lines(checkout, &["rev-list", &range]).await;
    };
    let mut own: Vec<String> = compared
        .iter()
        .filter_map(|line| line.strip_prefix("+ ").map(str::to_owned))
        .collect();
    // `cherry` skips merges; one that resolved something by hand has content of its own.
    for merge in lines(checkout, &["rev-list", "--merges", &range]).await? {
        let resolved = ["diff-tree", "--cc", "--no-commit-id", "-p", &merge];
        if !lines(checkout, &resolved).await?.is_empty() {
            own.push(merge);
        }
    }
    Ok(own)
}

async fn describe(checkout: &Path, commits: &[String]) -> AppResult<Vec<String>> {
    if commits.is_empty() {
        return Ok(Vec::new());
    }
    let mut args = vec!["log", "--no-walk=unsorted", "--format=%h %s"];
    args.extend(commits.iter().take(UnsavedWork::LISTED).map(String::as_str));
    lines(checkout, &args).await
}

fn count(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}
