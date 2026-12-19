//! Worktree creation and branch-name helpers.

use super::GitWorkspace;
use super::first_commit::ensure_git_work_tree;
use crate::RuntimeError;
use crate::git::cmd::git;
use kas_app::AppError;
use kas_domain::{AgentName, ProjectId};
use std::path::{Path, PathBuf};

pub(super) async fn create_worktree_inner(
    workspace: &GitWorkspace,
    project: ProjectId,
    agent: &AgentName,
    repo: &Path,
) -> Result<PathBuf, RuntimeError> {
    ensure_git_work_tree(repo)?;
    let path = workspace.worktree_path(project, agent, repo)?;
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|source| RuntimeError::io(format!("create {}", parent.display()), source))?;
    }
    let branch = worktree_branch_name(project, agent);
    let path_str = path.to_string_lossy();

    // Drop a stale registration / leftover directory so add can succeed.
    let _ = git(repo, &["worktree", "remove", "--force", path_str.as_ref()]).await;
    if path.exists() {
        let _ = tokio::fs::remove_dir_all(&path).await;
    }
    let _ = git(repo, &["worktree", "prune"]).await;

    if branch_exists(repo, &branch).await {
        if let Some(other) = branch_checkout_path(repo, &branch).await {
            return Err(RuntimeError::message(format!(
                "branch `{branch}` is already checked out at {}",
                other.display()
            )));
        }
        git(
            repo,
            &["worktree", "add", path_str.as_ref(), branch.as_str()],
        )
        .await?;
    } else {
        git(
            repo,
            &[
                "worktree",
                "add",
                "-b",
                branch.as_str(),
                path_str.as_ref(),
                "HEAD",
            ],
        )
        .await?;
    }
    Ok(path)
}

/// Stable short id: first 8 hex chars of the project UUID (no hyphens).
fn project_short_id(project: ProjectId) -> String {
    project
        .as_uuid()
        .as_simple()
        .to_string()
        .chars()
        .take(8)
        .collect()
}

/// Worktree branch: `kas/<project-short-id>/<agent-name>`.
fn worktree_branch_name(project: ProjectId, agent: &AgentName) -> String {
    format!("kas/{}/{}", project_short_id(project), agent.as_str())
}

/// Path where `branch` is currently checked out, if any (from `git worktree list --porcelain`).
async fn branch_checkout_path(repo: &Path, branch: &str) -> Option<PathBuf> {
    let output = git(repo, &["worktree", "list", "--porcelain"]).await.ok()?;
    let expected = format!("branch refs/heads/{branch}");
    let mut current_path: Option<PathBuf> = None;
    for line in output.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            current_path = Some(PathBuf::from(path));
        } else if line == expected {
            return current_path;
        } else if line.is_empty() {
            current_path = None;
        }
    }
    None
}

/// Plain user-facing copy when a branch is already checked out elsewhere.
const BRANCH_IN_USE_MESSAGE: &str =
    "Couldn't prepare the agent's working copy: the branch is in use by another worktree.";

fn is_branch_in_use_message(message: &str) -> bool {
    message.contains("already used by worktree") || message.contains("already checked out")
}

pub(super) fn map_create_worktree_error(err: RuntimeError) -> AppError {
    let message = err.to_string();
    if is_branch_in_use_message(&message) {
        tracing::warn!(raw = %message, "worktree create failed: branch already in use");
        AppError::Validation(BRANCH_IN_USE_MESSAGE.into())
    } else {
        AppError::from(err)
    }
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
        BRANCH_IN_USE_MESSAGE, map_create_worktree_error, project_short_id, worktree_branch_name,
    };
    use crate::RuntimeError;
    use kas_app::AppError;
    use kas_domain::{AgentName, ProjectId};
    use uuid::Uuid;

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
    fn branch_uses_kas_prefix_and_short_project_id() {
        let project =
            ProjectId::from_uuid(Uuid::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef));
        let agent = AgentName::new("worker").expect("agent");
        let short = project_short_id(project);
        assert_eq!(short.len(), 8);
        assert_eq!(
            worktree_branch_name(project, &agent),
            format!("kas/{short}/worker")
        );
        assert!(short.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn different_projects_get_different_branches() {
        let a = ProjectId::from_uuid(Uuid::from_u128(0x1111_0000_0000_0000_0000_0000_0000_0001));
        let b = ProjectId::from_uuid(Uuid::from_u128(0x2222_0000_0000_0000_0000_0000_0000_0002));
        let agent = AgentName::new("worker").expect("agent");
        assert_ne!(
            worktree_branch_name(a, &agent),
            worktree_branch_name(b, &agent)
        );
    }
}
