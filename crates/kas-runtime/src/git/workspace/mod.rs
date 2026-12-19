//! [`kas_app::Workspace`] adapter backed by `git worktree`.

mod create;
mod first_commit;
mod remove;

use crate::RuntimeError;
use kas_app::{
    AppResult, BranchReview, Checkpoint, CheckpointList, FileChange, MergeOutcome, Workspace,
    WorktreeRemoval,
};
use kas_domain::{AgentName, ProjectId};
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
        match create::create_worktree_inner(self, project, agent, repo).await {
            Ok(path) => Ok(path),
            Err(err) => Err(create::map_create_worktree_error(err)),
        }
    }

    async fn remove_worktree(&self, worktree: &Path) -> AppResult<WorktreeRemoval> {
        if !tokio::fs::try_exists(worktree).await.unwrap_or(false) {
            return Ok(WorktreeRemoval::Removed);
        }
        remove::ensure_under_base(&self.base, worktree).await?;
        remove::remove_worktree_inner(worktree, &[]).await
    }

    async fn create_first_commit(&self, repo: &Path) -> AppResult<()> {
        first_commit::create_first_commit_inner(repo, &[]).await
    }

    async fn branch_review(
        &self,
        repo: &Path,
        worktree: &Path,
        target: &str,
    ) -> AppResult<BranchReview> {
        super::review::branch_review(repo, worktree, target).await
    }

    async fn merge_branch(
        &self,
        repo: &Path,
        worktree: &Path,
        target: &str,
        message: &str,
    ) -> AppResult<MergeOutcome> {
        super::merge::merge_branch(repo, worktree, target, message).await
    }

    async fn create_checkpoint(
        &self,
        worktree: &Path,
        task: &str,
        label: &str,
    ) -> AppResult<Checkpoint> {
        super::checkpoint::create_checkpoint(worktree, task, label).await
    }

    async fn list_checkpoints(&self, worktree: &Path, task: &str) -> AppResult<CheckpointList> {
        super::checkpoint::list_checkpoints(worktree, task).await
    }

    async fn checkpoint_diff(
        &self,
        worktree: &Path,
        task: &str,
        number: u32,
    ) -> AppResult<Vec<FileChange>> {
        super::checkpoint::checkpoint_diff(worktree, task, number).await
    }

    async fn restore_checkpoint(&self, worktree: &Path, task: &str, number: u32) -> AppResult<()> {
        super::checkpoint::restore_checkpoint(worktree, task, number).await
    }

    async fn checkpoint_tasks(&self, repo: &Path) -> AppResult<Vec<(String, i64)>> {
        super::checkpoint::checkpoint_tasks(repo).await
    }

    async fn delete_checkpoints(
        &self,
        repo: &Path,
        task: &str,
        keep_newest: u32,
    ) -> AppResult<u32> {
        super::checkpoint::delete_checkpoints(repo, task, keep_newest).await
    }
}
