//! Project DTO on the wire.

use crate::ids::{ProjectId, RepoId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A git repository attached to a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProjectRepo {
    /// Repo id.
    pub id: RepoId,
    /// Display name.
    pub name: String,
    /// Absolute path on the daemon host.
    pub path: String,
    /// Default branch.
    pub default_branch: String,
}

/// Project as sent to and from the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Project {
    /// Project id.
    pub id: ProjectId,
    /// Display name.
    pub name: String,
    /// Creation time as Unix milliseconds.
    pub created_at: UnixMillis,
    /// Repositories attached to the project (the first one is the primary).
    pub repos: Vec<ProjectRepo>,
}
