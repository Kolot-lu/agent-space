//! Project storage marks, disk scan and safe removal ports.

use crate::AppResult;
use kas_domain::{AgentId, ProjectId, StorageItemKind, StorageMark};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

/// One path discovered while walking a zone (or a project's legacy worktree folder).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedNode {
    /// Kind of this path.
    pub kind: StorageItemKind,
    /// Path relative to the zone root (`/` separators). Legacy worktrees use `legacy/...`.
    pub rel_path: String,
    /// Absolute path on disk.
    pub abs_path: PathBuf,
    /// Allocated size including children.
    pub bytes: u64,
    /// Last modification time.
    pub modified_at: OffsetDateTime,
    /// Nested cache directories of a worktree.
    pub children: Vec<ScannedNode>,
    /// `git status --porcelain` is non-empty (worktrees only).
    pub dirty: bool,
    /// Branch has commits not in the default branch or upstream (worktrees only).
    pub unmerged: bool,
}

/// Result of one filesystem walk plus volume stats.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanSnapshot {
    /// Top-level items.
    pub items: Vec<ScannedNode>,
    /// Free bytes on the zone volume.
    pub volume_free_bytes: u64,
    /// Total bytes on the zone volume.
    pub volume_total_bytes: u64,
}

/// Default branch of one repository, keyed by the repository root path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoDefaultBranch {
    /// Absolute repository root.
    pub repo_path: PathBuf,
    /// Default branch of that repository.
    pub default_branch: String,
}

/// Walks a project zone, reports git facts for worktrees, and removes non-worktree paths.
#[async_trait::async_trait]
pub trait StorageScanner: Send + Sync {
    /// Walks `zone` and optional `legacy` worktree folder. Never follows symlinks.
    ///
    /// `branches` maps each repository root to its default branch. A worktree uses the
    /// branch of the repository whose folder name matches the worktree directory name.
    ///
    /// # Errors
    /// Runtime failures while reading the disk or running git.
    async fn scan(
        &self,
        zone: &Path,
        legacy: Option<&Path>,
        branches: &[RepoDefaultBranch],
    ) -> AppResult<ScanSnapshot>;

    /// Removes `target` if it is strictly under `zone`. Does not follow symlinks.
    ///
    /// Returns the allocated bytes that were present before removal.
    ///
    /// # Errors
    /// [`crate::AppError::Validation`] when `target` is outside `zone`.
    async fn remove_under(&self, zone: &Path, target: &Path) -> AppResult<u64>;

    /// True when `dir`, a directory inside `worktree`, is build output: ignored by git, with no
    /// tracked file in it and no `.env` file at its top. Anything unclear is `false`.
    async fn is_build_output(&self, worktree: &Path, dir: &Path) -> bool;

    /// Renames `from` to `to` on the same volume. Synchronous and quick, so it can run while
    /// command admission is held.
    ///
    /// # Errors
    /// Runtime failures of the rename.
    fn move_aside(&self, from: &Path, to: &Path) -> AppResult<()>;

    /// Creates `path` and parents when missing.
    ///
    /// # Errors
    /// Runtime failures when the directory cannot be created.
    async fn ensure_dir(&self, path: &Path) -> AppResult<()>;

    /// True when `a` and `b` live on different volumes. Missing paths compare as the same volume.
    fn different_volume(&self, a: &Path, b: &Path) -> bool;

    /// Free and total bytes of the volume that holds `path`.
    ///
    /// Returns `(0, 0)` when the volume cannot be determined. Blocking disk queries
    /// run off the async runtime.
    async fn volume_space(&self, path: &Path) -> (u64, u64);
}

/// Persisted Auto timers and agent approval requests.
#[async_trait::async_trait]
pub trait StorageMarks: Send + Sync {
    /// All marks for `project`.
    ///
    /// # Errors
    /// Storage failures.
    async fn get_all(&self, project: ProjectId) -> AppResult<Vec<StorageMark>>;

    /// Records that `rel_path` first became Auto at `since` (no-op if already set).
    ///
    /// # Errors
    /// Storage failures.
    async fn set_auto_since(
        &self,
        project: ProjectId,
        rel_path: &str,
        since: OffsetDateTime,
    ) -> AppResult<()>;

    /// Clears the Auto timer for `rel_path`.
    ///
    /// # Errors
    /// Storage failures.
    async fn clear_auto_since(&self, project: ProjectId, rel_path: &str) -> AppResult<()>;

    /// Records that `agent` asked to remove a Keep item.
    ///
    /// # Errors
    /// Storage failures.
    async fn request_approval(
        &self,
        project: ProjectId,
        rel_path: &str,
        agent: AgentId,
    ) -> AppResult<()>;

    /// Clears `approval_requested_by` for `rel_path`. No-op when the mark is missing.
    ///
    /// # Errors
    /// Storage failures.
    async fn clear_approval(&self, project: ProjectId, rel_path: &str) -> AppResult<()>;

    /// Drops the mark row for `rel_path`.
    ///
    /// # Errors
    /// Storage failures.
    async fn remove(&self, project: ProjectId, rel_path: &str) -> AppResult<()>;
}

/// Which agents keep a server running.
pub trait ServingAgents: Send + Sync {
    /// Agents with a server listening in their workspace.
    fn serving_agents(&self) -> std::collections::HashSet<kas_domain::AgentId>;
}

/// Which worktrees commands are using. The command queue implements it.
pub trait WorktreeUse: Send + Sync {
    /// Runs `act` when no command runs or is queued under `worktree`, holding off new commands
    /// meanwhile. `false` when a command is there and `act` did not run.
    fn while_no_command(&self, worktree: &Path, act: &mut dyn FnMut()) -> bool;
}
