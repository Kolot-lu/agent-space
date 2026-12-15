//! Git worktree lifecycle port.

use crate::AppResult;
use kas_domain::{AgentName, ProjectId};
use std::path::{Path, PathBuf};

/// Outcome of a safe [`Workspace::remove_worktree`] call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreeRemoval {
    /// The worktree directory was removed; its branch is left intact.
    Removed,
    /// Git refused removal because of uncommitted or untracked changes; the path is unchanged.
    KeptWithChanges,
}

/// Creates and removes agent worktrees outside the user's repository.
#[async_trait::async_trait]
pub trait Workspace: Send + Sync {
    /// Creates a git worktree of `repo` for the agent on branch `as/<agent>` and returns its path.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git or filesystem operations fail.
    async fn create_worktree(
        &self,
        project: ProjectId,
        agent: &AgentName,
        repo: &Path,
    ) -> AppResult<PathBuf>;

    /// Removes a previously created worktree without `--force`.
    ///
    /// Missing paths are a no-op ([`WorktreeRemoval::Removed`]). Only paths under the workspace
    /// base may be removed. Dirtiness is detected with `git status --porcelain` (locale-safe);
    /// dirty trees are kept ([`WorktreeRemoval::KeptWithChanges`]). The branch is never deleted.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] when the path is outside the worktrees directory,
    /// or [`crate::AppError::Runtime`] when git status/remove fails.
    async fn remove_worktree(&self, worktree: &Path) -> AppResult<WorktreeRemoval>;

    /// Stages everything and creates the first commit "Initial commit" in a repo with an unborn HEAD.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] when the repo already has commits or git has no
    /// user identity, or [`crate::AppError::Runtime`] when git operations fail.
    async fn create_first_commit(&self, repo: &Path) -> AppResult<()>;
}
