//! Git worktree lifecycle and branch review/merge port.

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

/// One path changed on the agent branch (committed and/or uncommitted).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    /// Path relative to the repository root.
    pub path: String,
    /// Lines added (`0` when unknown, e.g. binary or untracked).
    pub added: u32,
    /// Lines removed (`0` when unknown).
    pub removed: u32,
    /// True when git reports the file as binary.
    pub binary: bool,
}

/// Read-only snapshot of an agent branch against the repo default branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchReview {
    /// Agent branch name.
    pub branch: String,
    /// Repository default branch (merge target).
    pub target: String,
    /// Commits reachable from `branch` but not from `target`.
    pub commits_ahead: u32,
    /// Combined file stats for `merge-base(target, branch)..branch` plus uncommitted changes.
    pub files: Vec<FileChange>,
    /// Dirty paths in the worktree (tracked + untracked, not ignored).
    pub uncommitted_files: u32,
    /// Paths that would conflict when merging into `target` (empty = clean).
    pub conflicts: Vec<String>,
}

/// Result of [`Workspace::merge_branch`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeOutcome {
    /// New merge commit on the target branch.
    Merged {
        /// Full commit id of the merge.
        commit: String,
    },
    /// Branch has no commits and no changes beyond the target.
    NothingToMerge,
    /// Merge would conflict; nothing changed anywhere.
    Conflicts {
        /// Conflicted paths.
        files: Vec<String>,
    },
    /// Target is checked out in the user's repo with local changes.
    TargetDirty {
        /// Dirty paths in the user's repository checkout.
        files: Vec<String>,
    },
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

    /// Read-only review of the agent worktree's branch against `target`.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git operations fail.
    async fn branch_review(
        &self,
        repo: &Path,
        worktree: &Path,
        target: &str,
    ) -> AppResult<BranchReview>;

    /// Merges the agent worktree's branch into `target` (never force, never push, never deletes).
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] when git has no identity for an agent commit,
    /// [`crate::AppError::Busy`] when the target ref moves during compare-and-swap, or
    /// [`crate::AppError::Runtime`] when git operations fail.
    async fn merge_branch(
        &self,
        repo: &Path,
        worktree: &Path,
        target: &str,
        message: &str,
    ) -> AppResult<MergeOutcome>;
}
