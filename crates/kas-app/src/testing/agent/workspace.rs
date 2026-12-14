//! Workspace that returns deterministic worktree paths under a root directory.

use crate::AppResult;
use crate::ports::Workspace;
use crate::testing::util::lock;
use kas_domain::{AgentName, ProjectId};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Workspace that returns deterministic worktree paths under a root directory.
pub struct FakeWorkspace {
    root: PathBuf,
    created: Mutex<Vec<(ProjectId, String, PathBuf)>>,
}

impl FakeWorkspace {
    /// Creates a workspace that places worktrees under `root`.
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            created: Mutex::new(Vec::new()),
        }
    }

    /// Worktrees created so far: `(project, agent name, path)`.
    #[must_use]
    pub fn created(&self) -> Vec<(ProjectId, String, PathBuf)> {
        lock(&self.created).clone()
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

    async fn remove_worktree(&self, _worktree: &Path) -> AppResult<()> {
        Ok(())
    }

    async fn create_first_commit(&self, _repo: &Path) -> AppResult<()> {
        Ok(())
    }
}
