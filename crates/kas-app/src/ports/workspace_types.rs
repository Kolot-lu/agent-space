//! Plain data types returned by the [`super::Workspace`] port.

/// Outcome of a safe [`super::Workspace::remove_worktree`] call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreeRemoval {
    /// The worktree directory was removed; its branch is left intact.
    Removed,
    /// Git refused removal because of uncommitted or untracked changes; the path is unchanged.
    KeptWithChanges,
}

/// Result of [`super::Workspace::create_snapshot`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotCheckout {
    /// Snapshot directory, `<zone>/worktrees/<agent>/<repo dir>.ro`.
    pub path: std::path::PathBuf,
    /// An existing snapshot had uncommitted changes and was left as it was.
    pub kept_dirty: bool,
}

/// Outcome of [`super::Workspace::sync_worktree`]. History is never rewritten.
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

/// Result of [`super::Workspace::record_hand_in`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandInHead {
    /// Branch of the worktree.
    pub branch: String,
    /// Full commit id of its head.
    pub commit: String,
}

/// Result of [`super::Workspace::merge_branch`].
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

/// Result of [`super::Workspace::merge_candidate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CandidateOutcome {
    /// Candidate merge commit and the target head it was built on.
    Ready {
        /// Candidate merge commit.
        commit: String,
        /// Target head the candidate was built on.
        target_head: String,
    },
    /// Branch contained in target, nothing committed now.
    NothingToMerge,
    /// Merge would conflict; no ref was moved.
    Conflicts {
        /// Conflicted paths.
        files: Vec<String>,
    },
}

/// Working-copy status of one repository, from the last fetch (no network).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoGitStatus {
    /// Paths from `git status --porcelain`.
    pub dirty_files: u32,
    /// Commits on HEAD that the upstream does not have.
    pub ahead: u32,
    /// Commits on the upstream that HEAD does not have.
    pub behind: u32,
}

/// Result of [`super::Workspace::advance_target`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdvanceOutcome {
    /// Target now points at the candidate commit.
    Advanced,
    /// Target moved away from the expected head.
    TargetMoved,
    /// Target is checked out in the user's repo with local changes.
    TargetDirty {
        /// Dirty paths in the user's repository checkout.
        files: Vec<String>,
    },
}

/// Credentials for pushing over https. Never stored, logged or placed in a URL.
#[derive(Clone)]
pub struct PushAuth {
    /// Account name the forge expects with the token.
    pub username: String,
    /// Access token for this push only.
    pub token: kas_domain::SecretValue,
}

impl std::fmt::Debug for PushAuth {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PushAuth")
            .field("username", &self.username)
            .field("token", &self.token)
            .finish()
    }
}

/// Outcome of [`super::Workspace::push_branch`]. A refused push is an outcome, not an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushOutcome {
    /// The branch is on the remote at `sha`.
    Pushed {
        /// Commit the remote branch points to.
        sha: String,
    },
    /// The remote refused the push (not a fast-forward, protected branch, ...).
    Rejected {
        /// Redacted, human-readable reason.
        reason: String,
    },
}

/// Work in one checkout that exists only there: what the default branch does not have.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnsavedWork {
    /// Branch of the checkout; `None` when detached.
    pub branch: Option<String>,
    /// First changed or untracked paths.
    pub files: Vec<String>,
    /// All changed or untracked paths.
    pub file_count: u32,
    /// First commits missing from the default branch, `<short id> <subject>`.
    pub commits: Vec<String>,
    /// All commits missing from the default branch.
    pub commit_count: u32,
}

impl UnsavedWork {
    /// Entries kept in [`Self::files`] and [`Self::commits`].
    pub const LISTED: usize = 20;

    /// Nothing would be lost with this checkout.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.file_count == 0 && self.commit_count == 0
    }
}
