//! Worktree creation and branch-name helpers.

use super::GitWorkspace;
use super::first_commit::ensure_git_work_tree;
use super::leftover::{PathPrep, branch_checkout_path, prepare_worktree_path};
use crate::RuntimeError;
use crate::git::cmd::{git, git_raw};
use kas_app::{AppError, AppResult};
use kas_domain::{AgentName, plain_path};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub(super) async fn create_worktree_on_inner(
    zone: &Path,
    agent: &AgentName,
    repo: &Path,
    branch: &str,
    base: &str,
) -> AppResult<PathBuf> {
    ensure_git_work_tree(repo).map_err(map_create_worktree_error)?;
    ensure_branch_name(repo, branch)
        .await
        .map_err(map_create_worktree_error)?;
    ensure_branch_name(repo, base)
        .await
        .map_err(map_create_worktree_error)?;
    let path = GitWorkspace::zone_worktree_path(zone, agent, repo).map_err(AppError::from)?;
    let stored = plain_path(&path);
    match prepare_worktree_path(zone, repo, &path, branch).await? {
        PathPrep::Reuse => Ok(stored),
        PathPrep::Add => {
            add_worktree(repo, &path, branch, base)
                .await
                .map_err(map_create_worktree_error)?;
            Ok(stored)
        }
    }
}

/// Stable short id: first 8 hex chars of SHA-256 of the zone path.
fn zone_short_id(zone: &Path) -> String {
    let digest = Sha256::digest(zone.to_string_lossy().as_bytes());
    hex::encode(digest).chars().take(8).collect()
}

/// Worktree branch: `kas/<zone-short-id>/<agent-name>`.
pub(super) fn worktree_branch_name(zone: &Path, agent: &AgentName) -> String {
    format!("kas/{}/{}", zone_short_id(zone), agent.as_str())
}

pub(super) async fn agent_name_taken(
    zone: &Path,
    agent: &AgentName,
    repos: &[std::path::PathBuf],
) -> kas_app::AppResult<bool> {
    if crate::git::helpers::path_exists(&zone.join("worktrees").join(agent.as_str())).await? {
        return Ok(true);
    }
    let branch = format!("refs/heads/{}", worktree_branch_name(zone, agent));
    for repo in repos {
        let found =
            crate::git::cmd::git_raw(repo, &["show-ref", "--verify", "--quiet", &branch], &[])
                .await?;
        if found.status_success {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Default branch of `repo` (`symbolic-ref --short HEAD`), or `HEAD` when detached.
pub(super) async fn default_branch_name(repo: &Path) -> Result<String, RuntimeError> {
    match git(repo, &["symbolic-ref", "--short", "HEAD"]).await {
        Ok(name) if !name.trim().is_empty() => Ok(name.trim().to_owned()),
        _ => Ok("HEAD".into()),
    }
}

/// Plain user-facing copy when a branch is already checked out elsewhere.
const BRANCH_IN_USE_MESSAGE: &str =
    "Couldn't prepare the agent's working copy: the branch is in use by another worktree.";

fn is_branch_in_use_message(message: &str) -> bool {
    message.contains("already used by worktree")
}

pub(super) fn map_create_worktree_error(err: RuntimeError) -> AppError {
    let message = err.to_string();
    if is_branch_in_use_message(&message) {
        tracing::warn!(raw = %message, "worktree create failed: branch already in use");
        AppError::Validation(BRANCH_IN_USE_MESSAGE.into())
    } else if message.starts_with("invalid branch name")
        || message.contains("already checked out at")
    {
        AppError::Validation(message)
    } else {
        AppError::from(err)
    }
}

async fn ensure_branch_name(repo: &Path, name: &str) -> Result<(), RuntimeError> {
    if name == "HEAD" {
        return Ok(());
    }
    let result = git_raw(repo, &["check-ref-format", "--branch", name], &[])
        .await
        .map_err(|err| RuntimeError::message(err.to_string()))?;
    if result.status_success {
        Ok(())
    } else {
        Err(RuntimeError::message(format!(
            "invalid branch name `{name}`"
        )))
    }
}

async fn add_worktree(
    repo: &Path,
    path: &Path,
    branch: &str,
    base: &str,
) -> Result<(), RuntimeError> {
    if let Some(other) = branch_checkout_path(repo, branch).await {
        return Err(RuntimeError::message(format!(
            "branch `{branch}` is already checked out at {}",
            other.display()
        )));
    }
    let path_str = path.to_string_lossy();
    if branch_exists(repo, branch).await {
        git(repo, &["worktree", "add", path_str.as_ref(), branch]).await?;
    } else {
        git(
            repo,
            &["worktree", "add", "-b", branch, path_str.as_ref(), base],
        )
        .await?;
    }
    Ok(())
}

async fn branch_exists(repo: &Path, branch: &str) -> bool {
    git(
        repo,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )
    .await
    .is_ok()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::{
        BRANCH_IN_USE_MESSAGE, map_create_worktree_error, worktree_branch_name, zone_short_id,
    };
    use crate::RuntimeError;
    use kas_app::AppError;
    use kas_domain::AgentName;
    use std::path::Path;

    #[test]
    fn branch_in_use_maps_to_plain_validation_message() {
        let raw = RuntimeError::message(
            "git worktree add failed: fatal: 'kas/deadbeef/worker' is already used by worktree at /tmp/other",
        );
        let mapped = map_create_worktree_error(raw);
        match mapped {
            AppError::Validation(message) => {
                assert_eq!(message, BRANCH_IN_USE_MESSAGE);
                assert!(!message.contains("fatal:"));
                assert!(!message.contains("/tmp/"));
            }
            other => panic!("expected Validation, got {other:?}"),
        }
    }

    #[test]
    fn branch_uses_kas_prefix_and_short_zone_id() {
        let zone = Path::new("/zones/alpha/.kas");
        let agent = AgentName::new("worker").expect("agent");
        let short = zone_short_id(zone);
        assert_eq!(short, "f415e167");
        assert_eq!(
            worktree_branch_name(zone, &agent),
            format!("kas/{short}/worker")
        );
        assert!(short.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn different_zones_get_different_branches() {
        let agent = AgentName::new("worker").expect("agent");
        assert_ne!(
            worktree_branch_name(Path::new("/zones/a/.kas"), &agent),
            worktree_branch_name(Path::new("/zones/b/.kas"), &agent)
        );
    }
}
