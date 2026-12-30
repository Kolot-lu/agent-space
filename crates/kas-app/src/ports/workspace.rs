//! Git worktree lifecycle and branch review/merge port.

use crate::AppResult;
use kas_domain::AgentName;
use std::path::{Path, PathBuf};

pub use super::workspace_types::{
    AdvanceOutcome, BranchReview, CandidateOutcome, Checkpoint, CheckpointList, FileChange,
    HandInHead, MergeOutcome, PushAuth, PushOutcome, RepoGitStatus, SnapshotCheckout, SyncOutcome,
    UnsavedWork, WorktreeRemoval,
};

/// Which rule found the work of a hand-in in the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldRule {
    /// Each commit has a copy with the same patch there.
    Twins,
    /// The target's content already has every change, and more.
    Content,
}

/// The work of a hand-in that the target already holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldWork {
    /// How it was found.
    pub rule: HeldRule,
    /// Full ids of the commits it covers.
    pub commits: Vec<String>,
}

/// A commit whose patch the target does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingCommit {
    /// Full commit id.
    pub commit: String,
    /// First line of its message.
    pub subject: String,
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

    /// Creates a detached, read-only snapshot of `repo` at the head of `branch`, at
    /// `<zone>/worktrees/<agent>/<repo dir>.ro`. It has no branch of its own.
    ///
    /// An existing clean snapshot is moved to the current head; a dirty one is left untouched
    /// and reported through [`SnapshotCheckout::kept_dirty`]. Never deletes files. Remove it
    /// with [`Self::remove_worktree`].
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] when `branch` is unknown or the target path holds
    /// unknown files; or [`crate::AppError::Runtime`] when git or filesystem operations fail.
    async fn create_snapshot(
        &self,
        zone: &Path,
        agent: &AgentName,
        repo: &Path,
        branch: &str,
    ) -> AppResult<SnapshotCheckout>;

    /// Brings `worktree` in line with `target` without rewriting history.
    ///
    /// Dirty trees return [`SyncOutcome::Dirty`]. Behind-only trees are fast-forwarded.
    /// Diverged or already up-to-date trees are left unchanged. Never rebases, resets or forces.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git operations fail.
    async fn sync_worktree(&self, worktree: &Path, target: &str) -> AppResult<SyncOutcome>;

    /// Whether a worktree for `agent` would pick up earlier work: its folder under
    /// `<zone>/worktrees` exists, or one of `repos` already has its branch.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git or filesystem operations fail.
    async fn agent_name_taken(
        &self,
        zone: &Path,
        agent: &AgentName,
        repos: &[PathBuf],
    ) -> AppResult<bool>;

    /// Uncommitted files and own commits of `checkout`. A commit whose change is already in
    /// `default_branch` under another id does not count. An unknown branch or a failed
    /// comparison counts every commit; `None` (a detached snapshot) counts commits that no
    /// branch holds. A missing or empty directory holds nothing.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when the directory is not a readable checkout.
    async fn unsaved_work(
        &self,
        checkout: &Path,
        default_branch: Option<&str>,
    ) -> AppResult<UnsavedWork>;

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

    /// Commits a dirty agent worktree on its own branch and returns that branch and its head:
    /// the hand-in point of a task.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] when git has no identity for the commit, or
    /// [`crate::AppError::Runtime`] when the worktree is not on a branch or git fails.
    async fn record_hand_in(&self, worktree: &Path, message: &str) -> AppResult<HandInHead>;

    /// Keeps `commit` alive in `repo` under `refs/kas/hand-in/<task>`, whatever happens to
    /// the branch it was made on.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] for an invalid task id component, or
    /// [`crate::AppError::Runtime`] when git fails.
    async fn keep_commit(&self, repo: &Path, task: &str, commit: &str) -> AppResult<()>;

    /// Removes the ref made by [`Self::keep_commit`]; a missing ref is not an error.
    ///
    /// # Errors
    /// As [`Self::keep_commit`].
    async fn release_commit(&self, repo: &Path, task: &str) -> AppResult<()>;

    /// True when `repo` still has the commit object.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git cannot run.
    async fn commit_exists(&self, repo: &Path, commit: &str) -> AppResult<bool>;

    /// True when `commit` exists and is contained in `rev` (a branch or commit of `repo`).
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git cannot run.
    async fn is_ancestor(&self, repo: &Path, commit: &str, rev: &str) -> AppResult<bool>;

    /// Head of `branch` when it holds work that neither the recorded `commit` nor `target`
    /// has, so nobody has reviewed it. `None` when there is none or the branch is gone. The
    /// default is `None`, for fakes without branches.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git operations fail.
    async fn unseen_head(
        &self,
        _repo: &Path,
        _branch: &str,
        _commit: &str,
        _target: &str,
    ) -> AppResult<Option<String>> {
        Ok(None)
    }

    /// Commits of `commit` that `target` seems to have under another hash but with another
    /// change (same author, time and subject), as `(commit, lookalike)` pairs. Empty when
    /// there are none or nothing is left to merge. The default is empty, for fakes without
    /// history.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git operations fail.
    async fn lookalikes(
        &self,
        _repo: &Path,
        _commit: &str,
        _target: &str,
    ) -> AppResult<Vec<(String, String)>> {
        Ok(Vec::new())
    }

    /// How `target` holds the work between `base` and `commit` (without a `base`, since the
    /// two left a common commit); `None` when it does not, or there is no work in between.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git operations fail.
    async fn held_work(
        &self,
        _repo: &Path,
        _base: Option<&str>,
        _commit: &str,
        _target: &str,
    ) -> AppResult<Option<HeldWork>> {
        Ok(None)
    }

    /// Commits of `branch` and of `commit` that have no copy with the same patch in
    /// `target`; `None` when the adapter cannot tell.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git operations fail.
    async fn missing_commits(
        &self,
        _repo: &Path,
        _branch: &str,
        _commit: &str,
        _target: &str,
    ) -> AppResult<Option<Vec<MissingCommit>>> {
        Ok(None)
    }

    /// [`Self::branch_review`] of a recorded `commit`: later commits and dirty files of the
    /// agent are left out. `branch` only labels the result.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git operations fail.
    async fn commit_review(
        &self,
        repo: &Path,
        branch: &str,
        target: &str,
        commit: &str,
    ) -> AppResult<BranchReview>;

    /// [`Self::merge_branch`] of a recorded `commit`. Never touches the agent's worktree.
    ///
    /// # Errors
    /// As [`Self::merge_branch`].
    async fn merge_commit(
        &self,
        repo: &Path,
        commit: &str,
        target: &str,
        message: &str,
    ) -> AppResult<MergeOutcome>;

    /// [`Self::merge_candidate`] of a recorded `commit`. Never touches the agent's worktree.
    ///
    /// # Errors
    /// As [`Self::merge_candidate`].
    async fn candidate_commit(
        &self,
        repo: &Path,
        commit: &str,
        target: &str,
        message: &str,
    ) -> AppResult<CandidateOutcome>;

    /// [`Self::push_branch`] that pushes a recorded `commit` as `refs/heads/<branch>`.
    ///
    /// # Errors
    /// As [`Self::push_branch`].
    async fn push_commit(
        &self,
        repo: &Path,
        commit: &str,
        branch: &str,
        remote: &str,
        auth: Option<&PushAuth>,
    ) -> AppResult<PushOutcome>;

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

    /// The commit `worktree` is on; `None` when the adapter cannot tell.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git operations fail.
    async fn head_commit(&self, _worktree: &Path) -> AppResult<Option<String>> {
        Ok(None)
    }

    /// Commits a dirty agent worktree (`merge_branch` step 1), then builds a merge commit of `branch`
    /// into the current `target` head with `git merge-tree --write-tree` + `git commit-tree -p
    /// <target> -p <branch>`.
    ///
    /// Touches no ref and no checkout except the agent's own commit.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] when git has no identity for an agent commit, or
    /// [`crate::AppError::Runtime`] when git operations fail.
    async fn merge_candidate(
        &self,
        repo: &Path,
        worktree: &Path,
        target: &str,
        message: &str,
    ) -> AppResult<CandidateOutcome>;

    /// Checks out `commit` detached in the scratch checkout `<zone>/merge/<repo_name>` (created on
    /// first use with `git worktree add --detach`). Before checkout: `git reset --hard` + `git
    /// clean -fd` there (ignored files such as build caches are kept). Returns the scratch path.
    /// Only that path is ever reset or cleaned.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] when `repo_name` is not a single safe path
    /// component or the scratch path exists and is not a checkout of `repo`, or
    /// [`crate::AppError::Runtime`] when git or filesystem operations fail.
    async fn checkout_scratch(
        &self,
        zone: &Path,
        repo: &Path,
        repo_name: &str,
        commit: &str,
    ) -> AppResult<PathBuf>;

    /// Moves `target` from `expected` to `commit` (must be a descendant of `expected`). Target
    /// checked out in the user's `repo`: dirty → `TargetDirty`; HEAD ≠ expected → `TargetMoved`; else
    /// `git merge --ff-only`. Not checked out: `git update-ref refs/heads/<target> <commit>
    /// <expected>`; mismatch → `TargetMoved`.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] when `commit` is not a descendant of `expected`,
    /// or [`crate::AppError::Runtime`] when git operations fail.
    async fn advance_target(
        &self,
        repo: &Path,
        target: &str,
        expected: &str,
        commit: &str,
    ) -> AppResult<AdvanceOutcome>;

    /// Dirty file count and ahead/behind versus the upstream of the last fetch.
    ///
    /// Does not contact the remote. Missing upstream yields ahead = 0, behind = 0.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Runtime`] when git operations fail.
    async fn repo_status(&self, repo: &Path) -> AppResult<RepoGitStatus>;

    /// Pushes `branch` of `worktree` to `remote` as `refs/heads/<branch>:refs/heads/<branch>`.
    ///
    /// Never forces and never rewrites history. https remotes authenticate with `auth` through
    /// a short-lived askpass helper, never through the URL, argv or logs; ssh remotes use the
    /// user's own ssh setup (`auth` is `None`). A refusal (non-fast-forward, protected branch)
    /// is [`PushOutcome::Rejected`] with a redacted reason.
    ///
    /// # Errors
    /// Returns [`crate::AppError::Validation`] for an invalid branch name or a remote URL that
    /// carries credentials, or [`crate::AppError::Runtime`] when git cannot run.
    async fn push_branch(
        &self,
        repo: &Path,
        worktree: &Path,
        branch: &str,
        remote: &str,
        auth: Option<&PushAuth>,
    ) -> AppResult<PushOutcome>;
}
