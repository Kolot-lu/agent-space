//! Workspace that returns deterministic worktree paths under a root directory.

use crate::ports::{
    BranchReview, Checkpoint, CheckpointList, FileChange, MergeOutcome, SyncOutcome, Workspace,
    WorktreeRemoval,
};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::AgentName;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tokio::sync::oneshot;

/// Workspace that returns deterministic worktree paths under a root directory.
pub struct FakeWorkspace {
    #[allow(dead_code)]
    root: PathBuf,
    created: Mutex<Vec<(PathBuf, String, PathBuf)>>,
    removed: Mutex<Vec<PathBuf>>,
    keep_dirty: Mutex<bool>,
    fail_remove: Mutex<bool>,
    block_remove: Mutex<Option<oneshot::Receiver<()>>>,
    branch_reviews: Mutex<VecDeque<AppResult<BranchReview>>>,
    merge_outcomes: Mutex<VecDeque<AppResult<MergeOutcome>>>,
    checkpoints: Mutex<VecDeque<AppResult<Checkpoint>>>,
    checkpoint_lists: Mutex<VecDeque<AppResult<CheckpointList>>>,
    checkpoint_diffs: Mutex<VecDeque<AppResult<Vec<FileChange>>>>,
    restores: Mutex<VecDeque<AppResult<()>>>,
    #[allow(clippy::type_complexity)]
    checkpoint_task_lists: Mutex<VecDeque<AppResult<Vec<(String, i64)>>>>,
    deletes: Mutex<VecDeque<AppResult<u32>>>,
    create_calls: Mutex<Vec<(PathBuf, String, String)>>,
    restore_calls: Mutex<Vec<(PathBuf, String, u32)>>,
}

impl FakeWorkspace {
    /// Creates a workspace that places worktrees under `root`.
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            created: Mutex::new(Vec::new()),
            removed: Mutex::new(Vec::new()),
            keep_dirty: Mutex::new(false),
            fail_remove: Mutex::new(false),
            block_remove: Mutex::new(None),
            branch_reviews: Mutex::new(VecDeque::new()),
            merge_outcomes: Mutex::new(VecDeque::new()),
            checkpoints: Mutex::new(VecDeque::new()),
            checkpoint_lists: Mutex::new(VecDeque::new()),
            checkpoint_diffs: Mutex::new(VecDeque::new()),
            restores: Mutex::new(VecDeque::new()),
            checkpoint_task_lists: Mutex::new(VecDeque::new()),
            deletes: Mutex::new(VecDeque::new()),
            create_calls: Mutex::new(Vec::new()),
            restore_calls: Mutex::new(Vec::new()),
        }
    }

    /// Worktrees created so far: `(zone, agent name, path)`.
    #[must_use]
    pub fn created(&self) -> Vec<(PathBuf, String, PathBuf)> {
        lock(&self.created).clone()
    }

    /// Paths passed to [`Workspace::remove_worktree`].
    #[must_use]
    pub fn removed(&self) -> Vec<PathBuf> {
        lock(&self.removed).clone()
    }

    /// Next [`Workspace::remove_worktree`] returns [`WorktreeRemoval::KeptWithChanges`].
    pub fn keep_next_remove_dirty(&self) {
        *lock(&self.keep_dirty) = true;
    }

    /// Next [`Workspace::remove_worktree`] returns a runtime error.
    pub fn fail_next_remove(&self) {
        *lock(&self.fail_remove) = true;
    }

    /// Next [`Workspace::remove_worktree`] waits until the returned sender is dropped or sent.
    pub fn block_next_remove(&self) -> oneshot::Sender<()> {
        let (sender, receiver) = oneshot::channel();
        *lock(&self.block_remove) = Some(receiver);
        sender
    }

    /// Queues the next [`Workspace::branch_review`] result.
    pub fn push_branch_review(&self, result: AppResult<BranchReview>) {
        lock(&self.branch_reviews).push_back(result);
    }

    /// Queues the next [`Workspace::merge_branch`] result.
    pub fn push_merge_outcome(&self, result: AppResult<MergeOutcome>) {
        lock(&self.merge_outcomes).push_back(result);
    }

    /// Queues the next [`Workspace::create_checkpoint`] result.
    pub fn push_checkpoint(&self, result: AppResult<Checkpoint>) {
        lock(&self.checkpoints).push_back(result);
    }

    /// Queues the next [`Workspace::list_checkpoints`] result.
    pub fn push_checkpoint_list(&self, result: AppResult<CheckpointList>) {
        lock(&self.checkpoint_lists).push_back(result);
    }

    /// Queues the next [`Workspace::checkpoint_diff`] result.
    pub fn push_checkpoint_diff(&self, result: AppResult<Vec<FileChange>>) {
        lock(&self.checkpoint_diffs).push_back(result);
    }

    /// Queues the next [`Workspace::restore_checkpoint`] result.
    pub fn push_restore(&self, result: AppResult<()>) {
        lock(&self.restores).push_back(result);
    }

    /// Queues the next [`Workspace::checkpoint_tasks`] result.
    pub fn push_checkpoint_tasks(&self, result: AppResult<Vec<(String, i64)>>) {
        lock(&self.checkpoint_task_lists).push_back(result);
    }

    /// Queues the next [`Workspace::delete_checkpoints`] result.
    pub fn push_delete_checkpoints(&self, result: AppResult<u32>) {
        lock(&self.deletes).push_back(result);
    }

    /// Calls made to [`Workspace::create_checkpoint`]: `(worktree, task, label)`.
    #[must_use]
    pub fn create_checkpoint_calls(&self) -> Vec<(PathBuf, String, String)> {
        lock(&self.create_calls).clone()
    }

    /// Calls made to [`Workspace::restore_checkpoint`]: `(worktree, task, number)`.
    #[must_use]
    pub fn restore_checkpoint_calls(&self) -> Vec<(PathBuf, String, u32)> {
        lock(&self.restore_calls).clone()
    }
}

#[async_trait::async_trait]
impl Workspace for FakeWorkspace {
    async fn create_worktree(
        &self,
        zone: &Path,
        agent: &AgentName,
        repo: &Path,
    ) -> AppResult<PathBuf> {
        self.create_worktree_on(zone, agent, repo, "kas/fake", "main")
            .await
    }

    async fn create_worktree_on(
        &self,
        zone: &Path,
        agent: &AgentName,
        repo: &Path,
        _branch: &str,
        _base: &str,
    ) -> AppResult<PathBuf> {
        let repo_name = repo
            .file_name()
            .map_or_else(|| "repo".into(), |name| name.to_string_lossy().into_owned());
        let path = zone.join("worktrees").join(agent.as_str()).join(repo_name);
        let _ = std::fs::create_dir_all(&path);
        lock(&self.created).push((zone.to_path_buf(), agent.as_str().to_owned(), path.clone()));
        Ok(path)
    }

    async fn sync_worktree(&self, _worktree: &Path, _target: &str) -> AppResult<SyncOutcome> {
        Ok(SyncOutcome::UpToDate)
    }

    async fn remove_worktree(&self, _zone: &Path, worktree: &Path) -> AppResult<WorktreeRemoval> {
        let blocked = lock(&self.block_remove).take();
        if let Some(receiver) = blocked {
            let _ = receiver.await;
        }
        lock(&self.removed).push(worktree.to_path_buf());
        if *lock(&self.fail_remove) {
            *lock(&self.fail_remove) = false;
            return Err(AppError::Runtime("fake worktree remove failed".into()));
        }
        if *lock(&self.keep_dirty) {
            *lock(&self.keep_dirty) = false;
            return Ok(WorktreeRemoval::KeptWithChanges);
        }
        Ok(WorktreeRemoval::Removed)
    }

    async fn create_first_commit(&self, _repo: &Path) -> AppResult<()> {
        Ok(())
    }

    async fn branch_review(
        &self,
        _repo: &Path,
        _worktree: &Path,
        target: &str,
    ) -> AppResult<BranchReview> {
        if let Some(result) = lock(&self.branch_reviews).pop_front() {
            return result;
        }
        Ok(BranchReview {
            branch: "kas/fake/agent".into(),
            target: target.to_owned(),
            commits_ahead: 0,
            files: Vec::new(),
            uncommitted_files: 0,
            conflicts: Vec::new(),
        })
    }

    async fn merge_branch(
        &self,
        _repo: &Path,
        _worktree: &Path,
        _target: &str,
        _message: &str,
    ) -> AppResult<MergeOutcome> {
        if let Some(result) = lock(&self.merge_outcomes).pop_front() {
            return result;
        }
        Ok(MergeOutcome::NothingToMerge)
    }

    async fn create_checkpoint(
        &self,
        worktree: &Path,
        task: &str,
        label: &str,
    ) -> AppResult<Checkpoint> {
        lock(&self.create_calls).push((worktree.to_path_buf(), task.to_owned(), label.to_owned()));
        if let Some(result) = lock(&self.checkpoints).pop_front() {
            return result;
        }
        Ok(Checkpoint {
            number: 1,
            label: label.to_owned(),
            created_at: 0,
            commit: "fake-commit".into(),
            head: "fake-head".into(),
            files: 0,
            added: 0,
            removed: 0,
        })
    }

    async fn list_checkpoints(&self, _worktree: &Path, _task: &str) -> AppResult<CheckpointList> {
        if let Some(result) = lock(&self.checkpoint_lists).pop_front() {
            return result;
        }
        Ok(CheckpointList {
            items: Vec::new(),
            current: None,
        })
    }

    async fn checkpoint_diff(
        &self,
        _worktree: &Path,
        _task: &str,
        _number: u32,
    ) -> AppResult<Vec<FileChange>> {
        if let Some(result) = lock(&self.checkpoint_diffs).pop_front() {
            return result;
        }
        Ok(Vec::new())
    }

    async fn restore_checkpoint(&self, worktree: &Path, task: &str, number: u32) -> AppResult<()> {
        lock(&self.restore_calls).push((worktree.to_path_buf(), task.to_owned(), number));
        if let Some(result) = lock(&self.restores).pop_front() {
            return result;
        }
        Ok(())
    }

    async fn checkpoint_tasks(&self, _repo: &Path) -> AppResult<Vec<(String, i64)>> {
        if let Some(result) = lock(&self.checkpoint_task_lists).pop_front() {
            return result;
        }
        Ok(Vec::new())
    }

    async fn delete_checkpoints(
        &self,
        _repo: &Path,
        _task: &str,
        _keep_newest: u32,
    ) -> AppResult<u32> {
        if let Some(result) = lock(&self.deletes).pop_front() {
            return result;
        }
        Ok(0)
    }
}
