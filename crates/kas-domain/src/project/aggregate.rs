//! Project aggregate root.

use super::{
    IsolationMode, ProjectDescription, ProjectIcon, ProjectIdentity, ProjectMoved, ProjectPatch,
};
use crate::forge::ForgeSettings;
use crate::{DomainError, ProjectId, ProjectName, Repo};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

fn default_coordinator_can_edit_identity() -> bool {
    true
}

/// A project that groups agents, tasks and related configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    id: ProjectId,
    name: ProjectName,
    created_at: OffsetDateTime,
    root: PathBuf,
    description: Option<ProjectDescription>,
    icon: ProjectIcon,
    isolation: IsolationMode,
    repos: Vec<Repo>,
    /// When false, coordinator MCP identity edits are rejected.
    #[serde(default = "default_coordinator_can_edit_identity")]
    coordinator_can_edit_identity: bool,
    /// Optional override of the managed storage zone. `None` means `<root>/.kas`.
    #[serde(default)]
    storage_path: Option<PathBuf>,
    /// GitHub / GitLab connection. Old JSON rows omit this field and load as default.
    #[serde(default)]
    forge: ForgeSettings,
    /// Set when the project moved to another device; read-only here while set.
    #[serde(default)]
    moved: Option<ProjectMoved>,
}

impl Project {
    /// Creates a project with the given identity and creation time and no repos.
    ///
    /// Defaults: empty root (set via [`Self::set_root`]), no description, monogram icon,
    /// [`IsolationMode::InPlace`].
    #[must_use]
    pub fn new(id: ProjectId, name: ProjectName, created_at: OffsetDateTime) -> Self {
        Self {
            id,
            name,
            created_at,
            root: PathBuf::new(),
            description: None,
            icon: ProjectIcon::Monogram,
            isolation: IsolationMode::InPlace,
            repos: Vec::new(),
            coordinator_can_edit_identity: true,
            storage_path: None,
            forge: ForgeSettings::default(),
            moved: None,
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

    /// Absolute project folder.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Sets the absolute project root folder.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `root` is not absolute.
    pub fn set_root(&mut self, root: PathBuf) -> Result<(), DomainError> {
        if !root.is_absolute() {
            return Err(DomainError::Invalid {
                field: "root",
                reason: "must be an absolute path",
            });
        }
        self.root = root;
        Ok(())
    }

    /// Optional short description.
    #[must_use]
    pub fn description(&self) -> Option<&ProjectDescription> {
        self.description.as_ref()
    }

    /// Replaces or clears the description.
    pub fn set_description(&mut self, description: Option<ProjectDescription>) {
        self.description = description;
    }

    /// Project icon.
    #[must_use]
    pub fn icon(&self) -> &ProjectIcon {
        &self.icon
    }

    /// Replaces the icon.
    pub fn set_icon(&mut self, icon: ProjectIcon) {
        self.icon = icon;
    }

    /// Isolation mode for agents.
    #[must_use]
    pub fn isolation(&self) -> IsolationMode {
        self.isolation
    }

    /// Sets the isolation mode.
    pub fn set_isolation(&mut self, mode: IsolationMode) {
        self.isolation = mode;
    }

    /// Git repositories attached to this project.
    #[must_use]
    pub fn repos(&self) -> &[Repo] {
        &self.repos
    }

    pub(super) fn repos_mut(&mut self) -> &mut [Repo] {
        &mut self.repos
    }

    /// Replaces the project name.
    pub fn rename(&mut self, name: ProjectName) {
        self.name = name;
    }

    /// Optional storage-zone override. `None` means the zone is `<root>/.kas`.
    #[must_use]
    pub fn storage_path(&self) -> Option<&Path> {
        self.storage_path.as_deref()
    }

    /// Where the project moved to, when it did; the project is read-only here while set.
    #[must_use]
    pub const fn moved(&self) -> Option<&ProjectMoved> {
        self.moved.as_ref()
    }

    /// Marks the project as moved, or clears the mark after a Move back.
    pub fn set_moved(&mut self, moved: Option<ProjectMoved>) {
        self.moved = moved;
    }

    /// Sets or clears the storage-zone override.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `path` is `Some` and not absolute.
    pub fn set_storage_path(&mut self, path: Option<PathBuf>) -> Result<(), DomainError> {
        if let Some(path) = &path
            && !path.is_absolute()
        {
            return Err(DomainError::Invalid {
                field: "storage_path",
                reason: "must be an absolute path",
            });
        }
        self.storage_path = path;
        Ok(())
    }

    /// Whether the coordinator may edit name, description and icon.
    #[must_use]
    pub fn coordinator_can_edit_identity(&self) -> bool {
        self.coordinator_can_edit_identity
    }

    /// Turns coordinator identity editing on or off.
    pub fn set_coordinator_can_edit_identity(&mut self, enabled: bool) {
        self.coordinator_can_edit_identity = enabled;
    }

    /// Applies a partial identity patch (`Some` fields replace; description `Some(None)` clears).
    pub fn apply_patch(&mut self, patch: ProjectPatch) {
        if let Some(name) = patch.name {
            self.rename(name);
        }
        if let Some(description) = patch.description {
            self.set_description(description);
        }
        if let Some(icon) = patch.icon {
            self.set_icon(icon);
        }
        if let Some(storage_path) = patch.storage_path
            && self.set_storage_path(storage_path).is_err()
        {
            // Relative overrides are ignored; callers validate before apply.
        }
    }

    /// Snapshot of name, description and icon.
    #[must_use]
    pub fn identity(&self) -> ProjectIdentity {
        ProjectIdentity {
            name: self.name.clone(),
            description: self.description.clone(),
            icon: self.icon.clone(),
        }
    }

    /// Restores name, description and icon from a snapshot.
    pub fn restore_identity(&mut self, identity: ProjectIdentity) {
        self.name = identity.name;
        self.description = identity.description;
        self.icon = identity.icon;
    }

    /// Forge connection and pull-request options.
    #[must_use]
    pub fn forge(&self) -> &ForgeSettings {
        &self.forge
    }

    /// Replaces forge settings. Callers validate labels and mappings first.
    pub fn set_forge(&mut self, forge: ForgeSettings) {
        self.forge = forge;
    }

    /// Replaces repos. Every repo must belong to this project; names must be unique.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when a repo has the wrong `project_id` or a duplicate name.
    pub fn set_repos(&mut self, repos: Vec<Repo>) -> Result<(), DomainError> {
        for repo in &repos {
            if repo.project_id() != self.id {
                return Err(DomainError::Invalid {
                    field: "repos",
                    reason: "repo project_id must match project id",
                });
            }
        }
        for (index, repo) in repos.iter().enumerate() {
            if repos[..index]
                .iter()
                .any(|earlier| earlier.name() == repo.name())
            {
                return Err(DomainError::Invalid {
                    field: "repos",
                    reason: "repo names must be unique within a project",
                });
            }
        }
        self.repos = repos;
        Ok(())
    }
}
