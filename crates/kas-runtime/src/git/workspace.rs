//! [`kas_app::Workspace`] adapter backed by `git worktree`.

use crate::RuntimeError;
use kas_app::{AppError, AppResult, Workspace};
use kas_domain::{AgentName, ProjectId};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::Command;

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

async fn git(cwd: &Path, args: &[&str]) -> Result<String, RuntimeError> {
    let output = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|source| RuntimeError::io(format!("git {}", args.join(" ")), source))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(RuntimeError::message(format!(
            "git {} failed: {stderr}",
            args.join(" ")
        )))
    }
}
