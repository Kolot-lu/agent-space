//! Project aggregate root.

use crate::{ProjectId, ProjectName};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// A project that groups agents, tasks and related configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    id: ProjectId,
    name: ProjectName,
    created_at: OffsetDateTime,
}

impl Project {
    /// Creates a project with the given identity and creation time.
    #[must_use]
    pub fn new(id: ProjectId, name: ProjectName, created_at: OffsetDateTime) -> Self {
        Self {
            id,
            name,
            created_at,
        }
    }

    /// Project identifier.
    #[must_use]
    pub fn id(&self) -> ProjectId {
        self.id
    }

    /// Display name.
    #[must_use]
    pub fn name(&self) -> &ProjectName {
        &self.name
    }

    /// Creation timestamp.
    #[must_use]
    pub fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    /// Replaces the project name.
    pub fn rename(&mut self, name: ProjectName) {
        self.name = name;
    }
}
