//! Live changed paths in a worktree against a base branch.

use super::cmd::git;
use kas_app::{AppError, AppResult};
use std::collections::BTreeSet;
use std::path::Path;

/// Repo-relative changed paths: committed since `merge-base(HEAD, base)`, plus
/// staged, unstaged and untracked (not ignored) files. Sorted and unique.
pub(super) async fn changed_paths(worktree: &Path, base: &str) -> AppResult<Vec<String>> {
    let merge_base = merge_base(worktree, base).await?;
    let mut paths = BTreeSet::new();
    collect_name_only(
        &mut paths,
        worktree,
        &["diff", "--name-only", "-z", &merge_base, "HEAD"],
    )
    .await?;
    collect_name_only(&mut paths, worktree, &["diff", "--name-only", "-z", "HEAD"]).await?;
    collect_untracked(&mut paths, worktree).await?;
    Ok(paths.into_iter().collect())
}

async fn merge_base(worktree: &Path, base: &str) -> AppResult<String> {
    let out = git(worktree, &["merge-base", "HEAD", base])
        .await
        .map_err(AppError::from)?;
    let id = out.trim();
    if id.is_empty() {
        return Err(AppError::Runtime("git merge-base returned empty".into()));
    }
    Ok(id.to_owned())
}

async fn collect_name_only(
    into: &mut BTreeSet<String>,
    worktree: &Path,
    args: &[&str],
) -> AppResult<()> {
    let out = git(worktree, args).await.map_err(AppError::from)?;
    insert_nul_paths(into, &out);
    Ok(())
}

async fn collect_untracked(into: &mut BTreeSet<String>, worktree: &Path) -> AppResult<()> {
    let out = git(
        worktree,
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )
    .await
    .map_err(AppError::from)?;
    insert_nul_paths(into, &out);
    Ok(())
}

fn insert_nul_paths(into: &mut BTreeSet<String>, text: &str) {
    for raw in text.split('\0') {
        let path = raw.replace('\\', "/");
        let path = path.trim().trim_end_matches('/').to_owned();
        if !path.is_empty() {
            into.insert(path);
        }
    }
}
