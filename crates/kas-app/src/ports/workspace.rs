//! Git worktree lifecycle and branch review/merge port.

use crate::AppResult;
use kas_domain::AgentName;
use std::path::{Path, PathBuf};

/// Outcome of a safe [`Workspace::remove_worktree`] call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreeRemoval {
    /// The worktree directory was removed; its branch is left intact.
    Removed,
    /// Git refused removal because of uncommitted or untracked changes; the path is unchanged.
    KeptWithChanges,
}

/// Outcome of [`Workspace::sync_worktree`]. History is never rewritten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncOutcome {
    /// Worktree already contains `target`.
    UpToDate,
    /// Worktree was fast-forwarded onto `target`.
    FastForwarded {
        /// Number of commits brought in from `target`.
        commits: u32,
    },
    /// Branch and `target` have unique commits; nothing was changed.
    Diverged {
        /// Commits on the worktree branch that `target` does not have.
        ahead: u32,
        /// Commits on `target` that the worktree branch does not have.
        behind: u32,
    },
    /// Uncommitted or untracked files; nothing was changed.
    Dirty,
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

/// One worktree snapshot for a task (hidden git ref).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkpoint {
    /// 1-based number per task (`refs/agent-space/checkpoints/<task>/<number>`).
    pub number: u32,
    /// Commit subject / user-facing label.
    pub label: String,
    /// Committer unix seconds.
    pub created_at: i64,
    /// Snapshot commit id (tree = full worktree state).
    pub commit: String,
    /// Branch HEAD at snapshot time (the snapshot's only parent).
    pub head: String,
    /// Changed paths vs the previous (older) checkpoint; oldest vs its `head`.
    pub files: u32,
    /// Lines added in that comparison.
    pub added: u32,
    /// Lines removed in that comparison.
    pub removed: u32,
}

/// Checkpoints for one task, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointList {
    /// Snapshots newest first.
    pub items: Vec<Checkpoint>,
    /// Newest checkpoint whose tree and head match the current worktree, if any.
    pub current: Option<u32>,
}

/// Creates and removes agent worktrees outside the user's repository.
#[async_trait::async_trait]
pub trait Workspace: Send + Sync {
    /// Creates a git worktree of `repo` for the agent at `<zone>/worktrees/<agent>/<repo>`.
    ///
    /// Uses today's branch naming and the repository default branch as the start point.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] when the generated branch is already checked out
    /// elsewhere, the name is invalid, a leftover checkout at the target path has uncommitted
    /// changes, or that path holds unknown files; or [`crate::AppError::Runtime`] when git or
    /// filesystem operations fail. Creating a new branch from a base that is checked out is allowed.
    async fn create_worktree(
        &self,
        zone: &Path,
        agent: &AgentName,
        repo: &Path,
    ) -> AppResult<PathBuf>;

    /// Creates a git worktree of `repo` for the agent on `branch`, starting from `base` when
    /// the branch does not exist yet.
    ///
    /// Path is `<zone>/worktrees/<agent>/<repo_name>`. An existing `branch` is checked out;
    /// a missing branch is created from `base`.
    ///
    /// A leftover checkout of `branch` at the target path is reused. A clean leftover on another
    /// branch is removed without `--force` and replaced. Dirty or unknown leftovers are refused
    /// and left untouched.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] when `branch` or `base` is not a valid branch
    /// name, when `branch` is already checked out in the main checkout or another worktree,
    /// when a leftover checkout at the target path has uncommitted changes, or when that path
    /// holds unknown files; or [`crate::AppError::Runtime`] when git or filesystem operations fail.
    async fn create_worktree_on(
        &self,
        zone: &Path,
        agent: &AgentName,
        repo: &Path,
        branch: &str,
        base: &str,
    ) -> AppResult<PathBuf>;

    /// Brings `worktree` in line with `target` without rewriting history.
    ///
    /// Dirty trees return [`SyncOutcome::Dirty`]. Behind-only trees are fast-forwarded.
    /// Diverged or already up-to-date trees are left unchanged. Never rebases, resets or forces.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git operations fail.
    async fn sync_worktree(&self, worktree: &Path, target: &str) -> AppResult<SyncOutcome>;

    /// Removes a previously created worktree without `--force`.
    ///
    /// Missing paths are a no-op ([`WorktreeRemoval::Removed`]). Only paths under
    /// `<zone>/worktrees` or the legacy worktrees base may be removed. Dirtiness is detected
    /// with `git status --porcelain` (locale-safe); dirty trees are kept
    /// ([`WorktreeRemoval::KeptWithChanges`]). The branch is never deleted.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] when the path is outside the allowed roots,
    /// or [`crate::AppError::Runtime`] when git status/remove fails.
    async fn remove_worktree(&self, zone: &Path, worktree: &Path) -> AppResult<WorktreeRemoval>;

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

    /// Dirty paths in the user's `repo` checkout when `target` is the checked-out branch.
    ///
    /// Empty when `target` is not checked out there, or when the checkout is clean. Same check
    /// [`Self::merge_branch`] uses before merging into a checked-out target.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git operations fail.
    async fn target_dirty(&self, repo: &Path, target: &str) -> AppResult<Vec<String>>;

    /// Snapshots the worktree (committed + uncommitted, not ignored) under a hidden checkpoint ref.
    ///
    /// `number`: `None` allocates the next number; `Some(n)` creates only at `n` (existing ref →
    /// [`crate::AppError::Conflict`]).
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] for an invalid task id component or unborn HEAD,
    /// [`crate::AppError::Conflict`] when `number` is already taken, or
    /// [`crate::AppError::Runtime`] when git operations fail.
    async fn create_checkpoint(
        &self,
        worktree: &Path,
        task: &str,
        label: &str,
        number: Option<u32>,
    ) -> AppResult<Checkpoint>;

    /// Lists checkpoints for `task` (newest first) with per-step stats and `current`.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] for an invalid task id, or runtime failures.
    async fn list_checkpoints(&self, worktree: &Path, task: &str) -> AppResult<CheckpointList>;

    /// Diff of a checkpoint tree against the current worktree state.
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the number is missing,
    /// [`crate::AppError::Validation`] for an invalid task id, or runtime failures.
    async fn checkpoint_diff(
        &self,
        worktree: &Path,
        task: &str,
        number: u32,
    ) -> AppResult<Vec<FileChange>>;

    /// Restores the worktree to a checkpoint (caller already took a backup).
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] when the number is missing,
    /// [`crate::AppError::Validation`] for an invalid task id, or runtime failures.
    async fn restore_checkpoint(&self, worktree: &Path, task: &str, number: u32) -> AppResult<()>;

    /// Tasks that still have checkpoint refs in `repo`, with each task's newest `created_at`.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git operations fail.
    async fn checkpoint_tasks(&self, repo: &Path) -> AppResult<Vec<(String, i64)>>;

    /// Deletes oldest checkpoints of `task` beyond `keep_newest`; returns how many were deleted.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] for an invalid task id, or runtime failures.
    async fn delete_checkpoints(&self, repo: &Path, task: &str, keep_newest: u32)
    -> AppResult<u32>;

    /// Repo-relative changed paths in `worktree` versus `base`.
    ///
    /// Covers committed changes since `merge-base(HEAD, base)`, plus staged, unstaged and
    /// untracked (not ignored) files. Paths use `/` separators, sorted and unique.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git operations fail.
    async fn changed_paths(&self, worktree: &Path, base: &str) -> AppResult<Vec<String>>;
}
