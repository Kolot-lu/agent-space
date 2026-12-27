//! Agent working-directory placement.

use crate::RepoId;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// One repository checkout held by an agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoCheckout {
    /// Repo this checkout belongs to.
    pub repo: RepoId,
    /// Absolute worktree path.
    pub path: PathBuf,
}

/// Where an agent's working directory lives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentWorkspace {
    /// Agent edits directly in the project folder.
    InPlace {
        /// Working directory (project root).
        cwd: PathBuf,
    },
    /// Agent edits in a git worktree of one or more project repos.
    Worktree {
        /// Worktree path used as the process working directory.
        cwd: PathBuf,
        /// Repo of the cwd checkout.
        repo: RepoId,
        /// Additional checkouts besides the cwd repo. Old rows omit this and load empty.
        #[serde(default)]
        others: Vec<RepoCheckout>,
        /// Detached read-only snapshots of repos the role may only read. Old rows omit this.
        #[serde(default)]
        read_only: Vec<RepoCheckout>,
    },
    /// Agent may only read: it works inside a detached snapshot and has no branch.
    ReadOnly {
        /// Snapshot path used as the process working directory.
        cwd: PathBuf,
        /// Every snapshot, the cwd one first.
        read_only: Vec<RepoCheckout>,
    },
}

impl AgentWorkspace {
    /// The empty folder of an agent that holds no repository at all.
    #[must_use]
    pub fn idle_folder(&self) -> Option<&Path> {
        match self {
            Self::ReadOnly { cwd, read_only } if read_only.is_empty() => Some(cwd),
            _ => None,
        }
    }

    /// Returns the working directory for this workspace.
    #[must_use]
    pub fn cwd(&self) -> &Path {
        match self {
            Self::InPlace { cwd } | Self::Worktree { cwd, .. } | Self::ReadOnly { cwd, .. } => cwd,
        }
    }

    /// Every writable checkout of this workspace, cwd first.
    #[must_use]
    pub fn checkouts(&self) -> Vec<RepoCheckout> {
        match self {
            Self::InPlace { .. } | Self::ReadOnly { .. } => Vec::new(),
            Self::Worktree {
                cwd, repo, others, ..
            } => {
                let mut checkouts = Vec::with_capacity(1 + others.len());
                checkouts.push(RepoCheckout {
                    repo: *repo,
                    path: cwd.clone(),
                });
                checkouts.extend(others.iter().cloned());
                checkouts
            }
        }
    }

    /// Read-only snapshots (never listed by [`Self::checkouts`]).
    #[must_use]
    pub fn read_only_checkouts(&self) -> &[RepoCheckout] {
        match self {
            Self::InPlace { .. } => &[],
            Self::Worktree { read_only, .. } | Self::ReadOnly { read_only, .. } => read_only,
        }
    }

    /// Path of the checkout of `repo`, when the agent holds one.
    #[must_use]
    pub fn checkout_of(&self, repo: RepoId) -> Option<&Path> {
        match self {
            Self::InPlace { .. } | Self::ReadOnly { .. } => None,
            Self::Worktree {
                cwd,
                repo: held,
                others,
                ..
            } => {
                if *held == repo {
                    return Some(cwd.as_path());
                }
                others
                    .iter()
                    .find(|item| item.repo == repo)
                    .map(|item| item.path.as_path())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn repo(n: u128) -> RepoId {
        RepoId::from_uuid(Uuid::from_u128(n))
    }

    fn two_repo_worktree() -> AgentWorkspace {
        AgentWorkspace::Worktree {
            cwd: PathBuf::from("/wt/backend"),
            repo: repo(1),
            others: vec![RepoCheckout {
                repo: repo(2),
                path: PathBuf::from("/wt/frontend"),
            }],
            read_only: vec![RepoCheckout {
                repo: repo(3),
                path: PathBuf::from("/wt/shared.ro"),
            }],
        }
    }

    #[test]
    fn workspace_cwd() {
        let path = PathBuf::from("/tmp/cwd");
        let in_place = AgentWorkspace::InPlace { cwd: path.clone() };
        assert_eq!(in_place.cwd(), Path::new("/tmp/cwd"));
        let worktree = AgentWorkspace::Worktree {
            cwd: path,
            repo: repo(1),
            others: Vec::new(),
            read_only: Vec::new(),
        };
        assert_eq!(worktree.cwd(), Path::new("/tmp/cwd"));
    }

    #[test]
    fn old_worktree_json_without_others_loads() {
        let json =
            r#"{"kind":"worktree","cwd":"/wt","repo":"00000000-0000-0000-0000-000000000001"}"#;
        let loaded: AgentWorkspace = serde_json::from_str(json).unwrap();
        assert_eq!(
            loaded,
            AgentWorkspace::Worktree {
                cwd: PathBuf::from("/wt"),
                repo: repo(1),
                others: Vec::new(),
                read_only: Vec::new(),
            }
        );
    }

    #[test]
    fn checkouts_put_cwd_first_and_inplace_is_empty() {
        let in_place = AgentWorkspace::InPlace {
            cwd: PathBuf::from("/proj"),
        };
        assert_eq!(in_place.checkouts(), Vec::<RepoCheckout>::new());
        let worktree = two_repo_worktree();
        let checkouts = worktree.checkouts();
        assert_eq!(checkouts[0].repo, repo(1));
        assert_eq!(checkouts[0].path, PathBuf::from("/wt/backend"));
        assert_eq!(checkouts[1].repo, repo(2));
        assert_eq!(checkouts[1].path, PathBuf::from("/wt/frontend"));
    }

    #[test]
    fn checkout_of_finds_cwd_and_others() {
        let worktree = two_repo_worktree();
        assert_eq!(
            worktree.checkout_of(repo(1)),
            Some(Path::new("/wt/backend"))
        );
        assert_eq!(
            worktree.checkout_of(repo(2)),
            Some(Path::new("/wt/frontend"))
        );
        assert_eq!(worktree.checkout_of(repo(3)), None);
        assert_eq!(worktree.read_only_checkouts()[0].repo, repo(3));
        assert_eq!(worktree.checkouts().len(), 2);
        let in_place = AgentWorkspace::InPlace {
            cwd: PathBuf::from("/proj"),
        };
        assert_eq!(in_place.checkout_of(repo(1)), None);
    }
}
