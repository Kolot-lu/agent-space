//! Agent working-directory placement.

use crate::RepoId;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Where an agent's working directory lives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentWorkspace {
    /// Agent edits directly in the project folder.
    InPlace {
        /// Working directory (project root).
        cwd: PathBuf,
    },
    /// Agent edits in a git worktree of one project repo.
    Worktree {
        /// Worktree path.
        cwd: PathBuf,
        /// Repo the worktree belongs to.
        repo: RepoId,
    },
}

impl AgentWorkspace {
    /// Returns the working directory for this workspace.
    #[must_use]
    pub fn cwd(&self) -> &Path {
        match self {
            Self::InPlace { cwd } | Self::Worktree { cwd, .. } => cwd,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn workspace_cwd() {
        let path = PathBuf::from("/tmp/cwd");
        let in_place = AgentWorkspace::InPlace { cwd: path.clone() };
        assert_eq!(in_place.cwd(), Path::new("/tmp/cwd"));
        let worktree = AgentWorkspace::Worktree {
            cwd: path,
            repo: RepoId::from_uuid(Uuid::from_u128(1)),
        };
        assert_eq!(worktree.cwd(), Path::new("/tmp/cwd"));
    }
}
