//! Workspace that returns deterministic worktree paths under a root directory.

use crate::ports::{Workspace, WorktreeRemoval};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{AgentName, ProjectId};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tokio::sync::oneshot;

/// Workspace that returns deterministic worktree paths under a root directory.
pub struct FakeWorkspace {
    root: PathBuf,
    created: Mutex<Vec<(ProjectId, String, PathBuf)>>,
    removed: Mutex<Vec<PathBuf>>,
    keep_dirty: Mutex<bool>,
    fail_remove: Mutex<bool>,
    block_remove: Mutex<Option<oneshot::Receiver<()>>>,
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
        }
    }

    /// Worktrees created so far: `(project, agent name, path)`.
    #[must_use]
    pub fn created(&self) -> Vec<(ProjectId, String, PathBuf)> {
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
}

#[async_trait::async_trait]
impl Workspace for FakeWorkspace {
    async fn create_worktree(
        &self,
        project: ProjectId,
        agent: &AgentName,
        _repo: &Path,
    ) -> AppResult<PathBuf> {
        let path = self.root.join(format!("as-{}", agent.as_str()));
        lock(&self.created).push((project, agent.as_str().to_owned(), path.clone()));
        Ok(path)
    }

    async fn remove_worktree(&self, worktree: &Path) -> AppResult<WorktreeRemoval> {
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
}
