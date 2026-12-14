//! [`kas_app::Workspace`] adapter backed by `git worktree`.

use super::cmd::{git, git_with_env};
use crate::RuntimeError;
use kas_app::{AppError, AppResult, Workspace};
use kas_domain::{AgentName, ProjectId};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Creates and removes agent worktrees under a configurable base directory.
///
/// Layout: `{base}/{project_id}/{agent_name}/{repo_name}`.
pub struct GitWorkspace {
    base: PathBuf,
}

impl GitWorkspace {
    /// Builds a workspace root at `base`, creating the directory if needed.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when `base` cannot be created.
    pub fn new(base: PathBuf) -> Result<Self, RuntimeError> {
        std::fs::create_dir_all(&base).map_err(|source| {
            RuntimeError::io(format!("create workspace base {}", base.display()), source)
        })?;
        Ok(Self { base })
    }

    fn worktree_path(
        &self,
        project: ProjectId,
        agent: &AgentName,
        repo: &Path,
    ) -> Result<PathBuf, RuntimeError> {
        let repo_name = repo.file_name().ok_or_else(|| {
            RuntimeError::message(format!("repo path has no name: {}", repo.display()))
        })?;
        Ok(self
            .base
            .join(project.to_string())
            .join(agent.as_str())
            .join(repo_name))
    }
}

#[async_trait::async_trait]
impl Workspace for GitWorkspace {
    async fn create_worktree(
        &self,
        project: ProjectId,
        agent: &AgentName,
        repo: &Path,
    ) -> AppResult<PathBuf> {
        create_worktree_inner(self, project, agent, repo)
            .await
            .map_err(AppError::from)
    }

    async fn remove_worktree(&self, worktree: &Path) -> AppResult<()> {
        remove_worktree_inner(worktree)
            .await
            .map_err(AppError::from)
    }

    async fn create_first_commit(&self, repo: &Path) -> AppResult<()> {
        create_first_commit_inner(repo, &[]).await
    }
}

async fn create_first_commit_inner(repo: &Path, extra_env: &[(&str, &OsStr)]) -> AppResult<()> {
    ensure_git_work_tree(repo).map_err(AppError::from)?;
    if git_with_env(repo, &["rev-parse", "--verify", "HEAD"], extra_env)
        .await
        .is_ok()
    {
        return Err(AppError::Validation(
            "repository already has commits".into(),
        ));
    }
    let has_name = git_with_env(repo, &["config", "--get", "user.name"], extra_env)
        .await
        .is_ok_and(|value| !value.trim().is_empty());
    let has_email = git_with_env(repo, &["config", "--get", "user.email"], extra_env)
        .await
        .is_ok_and(|value| !value.trim().is_empty());
    if !has_name || !has_email {
        return Err(AppError::Validation(
            "git user.name and user.email are not set; configure them before creating the first commit"
                .into(),
        ));
    }
    git_with_env(repo, &["add", "-A"], extra_env)
        .await
        .map_err(AppError::from)?;
    git_with_env(repo, &["commit", "-m", "Initial commit"], extra_env)
        .await
        .map_err(AppError::from)?;
    Ok(())
}

async fn create_worktree_inner(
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
    let branch = format!("as/{}", agent.as_str());
    let path_str = path.to_string_lossy();

    // Drop a stale registration / leftover directory so add can succeed.
    let _ = git(repo, &["worktree", "remove", "--force", path_str.as_ref()]).await;
    if path.exists() {
        let _ = tokio::fs::remove_dir_all(&path).await;
    }
    let _ = git(repo, &["worktree", "prune"]).await;

    if branch_exists(repo, &branch).await {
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

async fn remove_worktree_inner(worktree: &Path) -> Result<(), RuntimeError> {
    let path_str = worktree.to_string_lossy();
    if let Ok(common) = git(worktree, &["rev-parse", "--git-common-dir"]).await {
        let common = common.trim();
        let git_dir = if Path::new(common).is_absolute() {
            PathBuf::from(common)
        } else {
            worktree.join(common)
        };
        if git(
            &git_dir,
            &["worktree", "remove", "--force", path_str.as_ref()],
        )
        .await
        .is_ok()
        {
            return Ok(());
        }
    }
    if worktree.exists() {
        tokio::fs::remove_dir_all(worktree)
            .await
            .map_err(|source| {
                RuntimeError::io(format!("remove worktree {}", worktree.display()), source)
            })?;
    }
    Ok(())
}

fn ensure_git_work_tree(repo: &Path) -> Result<(), RuntimeError> {
    if !repo.join(".git").exists() {
        return Err(RuntimeError::message(format!(
            "not a git work tree: {}",
            repo.display()
        )));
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
mod first_commit_tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::create_first_commit_inner;
    use kas_app::AppError;
    use std::ffi::OsStr;
    use std::process::Command;
    use tempfile::tempdir;

    #[tokio::test]
    async fn create_first_commit_requires_identity() {
        let home = tempdir().expect("home");
        let repo_dir = tempdir().expect("repo");
        let init = Command::new("git")
            .args(["init", "-b", "main"])
            .current_dir(repo_dir.path())
            .env("HOME", home.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .status()
            .expect("git init");
        assert!(init.success());
        std::fs::write(repo_dir.path().join("file.txt"), "x\n").expect("write");
        let env = [
            ("HOME", home.path().as_os_str()),
            ("GIT_CONFIG_GLOBAL", OsStr::new("/dev/null")),
            ("GIT_CONFIG_NOSYSTEM", OsStr::new("1")),
        ];
        let err = create_first_commit_inner(repo_dir.path(), &env)
            .await
            .expect_err("no identity");
        assert!(matches!(
            err,
            AppError::Validation(msg) if msg.contains("user.name")
        ));
    }
}
