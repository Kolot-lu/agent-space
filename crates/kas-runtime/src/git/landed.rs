//! Whether a branch already has the work of a commit, however it got there.

use super::cmd::{git, git_raw};
use super::helpers::is_ancestor;
use super::merge::rev_parse;
use super::review::merge_tree_result;
use kas_app::AppResult;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// True when there is nothing of `commit` left to merge into `target`: it is contained, a
/// merge would change nothing, or every commit of it has a copy with the same patch there.
pub(super) async fn landed(repo: &Path, commit: &str, target: &str) -> AppResult<bool> {
    if is_ancestor(repo, commit, target, &[]).await? {
        return Ok(true);
    }
    if let Ok(tree) = merge_tree_result(repo, target, commit).await? {
        let target_tree = rev_parse(repo, &format!("{target}^{{tree}}"), &[]).await?;
        if tree == target_tree {
            return Ok(true);
        }
    }
    copied(repo, commit, target).await
}

/// Head of `branch` when it holds work that neither `commit` nor `target` has; `None` for a
/// missing branch.
pub(super) async fn unseen_head(
    repo: &Path,
    branch: &str,
    commit: &str,
    target: &str,
) -> AppResult<Option<String>> {
    let spec = format!("refs/heads/{branch}^{{commit}}");
    let found = git_raw(repo, &["rev-parse", "--verify", "--quiet", &spec], &[]).await?;
    if !found.status_success {
        return Ok(None);
    }
    let head = found.stdout.trim().to_owned();
    if is_ancestor(repo, &head, commit, &[]).await? || landed(repo, &head, target).await? {
        return Ok(None);
    }
    Ok(Some(head))
}

/// Commits of `commit` that `target` seems to have under another hash, but with another
/// change: same author, time and subject, as an amend or a resolved rebase leaves them.
/// Each pair is `(commit of the branch, its lookalike in target)`. Empty once landed.
pub(super) async fn lookalikes(
    repo: &Path,
    commit: &str,
    target: &str,
) -> AppResult<Vec<(String, String)>> {
    if landed(repo, commit, target).await? {
        return Ok(Vec::new());
    }
    let missing = patches(repo, commit, target).await?.missing;
    if missing.is_empty() {
        return Ok(Vec::new());
    }
    let own = identities(repo, &format!("{target}..{commit}")).await?;
    let theirs: HashMap<String, String> = identities(repo, &format!("{commit}..{target}"))
        .await?
        .into_iter()
        .map(|(sha, identity)| (identity, sha))
        .collect();
    Ok(own
        .into_iter()
        .filter(|(sha, _)| missing.contains(sha))
        .filter_map(|(sha, identity)| theirs.get(&identity).map(|twin| (sha, twin.clone())))
        .collect())
}

/// Commits of a range split by whether `target` has the same patch.
struct Patches {
    found: usize,
    missing: HashSet<String>,
}

async fn patches(repo: &Path, commit: &str, target: &str) -> AppResult<Patches> {
    let out = git(repo, &["cherry", target, commit]).await?;
    let mut patches = Patches {
        found: 0,
        missing: HashSet::new(),
    };
    for line in out.lines() {
        match line.split_once(' ') {
            Some(("-", _)) => patches.found += 1,
            Some(("+", sha)) => {
                patches.missing.insert(sha.to_owned());
            }
            _ => {}
        }
    }
    Ok(patches)
}

/// Merge commits may carry their own changes, which patches do not show, so a range with one
/// never counts as copied.
async fn copied(repo: &Path, commit: &str, target: &str) -> AppResult<bool> {
    let range = format!("{target}..{commit}");
    if !git(repo, &["rev-list", "--merges", &range])
        .await?
        .trim()
        .is_empty()
    {
        return Ok(false);
    }
    let patches = patches(repo, commit, target).await?;
    Ok(patches.found > 0 && patches.missing.is_empty())
}

/// `(sha, author + time + subject)` of each non-merge commit in `range`.
async fn identities(repo: &Path, range: &str) -> AppResult<Vec<(String, String)>> {
    let format = "--format=%H%x09%an%x09%ae%x09%at%x09%s";
    let out = git(repo, &["log", "--no-merges", format, range]).await?;
    Ok(out
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(sha, identity)| (sha.to_owned(), identity.to_owned()))
        .collect())
}
