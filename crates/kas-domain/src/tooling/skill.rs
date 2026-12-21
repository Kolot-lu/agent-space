//! Skill source, stored skill and add-input.

use super::names::SkillName;
use super::roles::RoleFilter;
use crate::{DomainError, ProjectId, SkillId};
use serde::{Deserialize, Serialize};

/// Where the skill files come from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SkillSource {
    /// Copied from a local folder.
    Folder {
        /// Source folder path.
        path: String,
    },
    /// Cloned from a git URL.
    Git {
        /// Repository URL.
        url: String,
        /// Optional revision.
        rev: Option<String>,
    },
    /// Read from a folder already in the project repo.
    Repo {
        /// Path inside the repo.
        path: String,
    },
}

/// Fields needed to add a skill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillInput {
    name: SkillName,
    source: SkillSource,
    roles: RoleFilter,
}

impl SkillInput {
    /// Validates name and roles.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when roles are empty.
    pub fn new(
        name: SkillName,
        source: SkillSource,
        roles: RoleFilter,
    ) -> Result<Self, DomainError> {
        let roles = RoleFilter::new(roles)?;
        Ok(Self {
            name,
            source,
            roles,
        })
    }

    /// Skill name.
    #[must_use]
    pub fn name(&self) -> &SkillName {
        &self.name
    }

    /// Source.
    #[must_use]
    pub fn source(&self) -> &SkillSource {
        &self.source
    }

    /// Role filter.
    #[must_use]
    pub fn roles(&self) -> &RoleFilter {
        &self.roles
    }
}

/// A skill in the global library or in one project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    id: SkillId,
    project: Option<ProjectId>,
    #[serde(flatten)]
    input: SkillInput,
    description: String,
    enabled: bool,
    digest: String,
}

impl Skill {
    /// Builds a skill after validating roles. `project` is `None` for the global library.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when roles are empty.
    pub fn new(
        id: SkillId,
        project: Option<ProjectId>,
        input: SkillInput,
        description: String,
        enabled: bool,
        digest: String,
    ) -> Result<Self, DomainError> {
        let input = SkillInput::new(input.name, input.source, input.roles)?;
        Ok(Self {
            id,
            project,
            input,
            description,
            enabled,
            digest,
        })
    }

    /// Skill id.
    #[must_use]
    pub const fn id(&self) -> SkillId {
        self.id
    }

    /// Owning project, or `None` when the skill is global.
    #[must_use]
    pub const fn project(&self) -> Option<ProjectId> {
        self.project
    }

    /// Skill name, unique in its scope.
    #[must_use]
    pub fn name(&self) -> &SkillName {
        self.input.name()
    }

    /// Short description from `SKILL.md`.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Source.
    #[must_use]
    pub fn source(&self) -> &SkillSource {
        self.input.source()
    }

    /// Role filter.
    #[must_use]
    pub fn roles(&self) -> &RoleFilter {
        self.input.roles()
    }

    /// Whether the skill is offered at launch.
    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    /// SHA-256 of the copied folder. Changes only on refresh.
    #[must_use]
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// Copy of this skill with a new role filter.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when roles are empty.
    pub fn with_roles(&self, roles: RoleFilter) -> Result<Self, DomainError> {
        let input = SkillInput::new(self.input.name.clone(), self.input.source.clone(), roles)?;
        Ok(Self {
            input,
            ..self.clone()
        })
    }

    /// Copy of this skill after a re-import. Roles and the enabled flag stay.
    #[must_use]
    pub fn refreshed(&self, description: String, digest: String, source: SkillSource) -> Self {
        Self {
            input: SkillInput {
                name: self.input.name.clone(),
                source,
                roles: self.input.roles.clone(),
            },
            description,
            digest,
            ..self.clone()
        }
    }
}
