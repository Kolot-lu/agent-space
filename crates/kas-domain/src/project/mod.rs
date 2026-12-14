//! Project aggregate root.

mod identity;

pub use identity::{IconColor, IsolationMode, ProjectDescription, ProjectIcon};

use crate::{DomainError, ProjectId, ProjectName, Repo};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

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

    /// Replaces the project name.
    pub fn rename(&mut self, name: ProjectName) {
        self.name = name;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RepoId, RepoName};
    use uuid::Uuid;

    fn project() -> Project {
        Project::new(
            ProjectId::from_uuid(Uuid::from_u128(10)),
            ProjectName::new("Demo").unwrap(),
            OffsetDateTime::UNIX_EPOCH,
        )
    }

    fn repo(project_id: ProjectId, name: &str) -> Repo {
        Repo::new(
            RepoId::from_uuid(Uuid::from_u128(1)),
            project_id,
            RepoName::new(name).unwrap(),
            PathBuf::from("/tmp/repo"),
            "main".into(),
            None,
            Vec::new(),
        )
        .unwrap()
    }

    #[test]
    fn set_repos_rejects_wrong_project_id() {
        let mut project = project();
        let other = ProjectId::from_uuid(Uuid::from_u128(99));
        let err = project.set_repos(vec![repo(other, "main")]).unwrap_err();
        assert_eq!(
            err,
            DomainError::Invalid {
                field: "repos",
                reason: "repo project_id must match project id",
            }
        );
        assert_eq!(project.repos(), &[]);
    }

    #[test]
    fn set_repos_rejects_duplicate_names() {
        let mut project = project();
        let id = project.id();
        let err = project
            .set_repos(vec![repo(id, "main"), repo(id, "main")])
            .unwrap_err();
        assert_eq!(
            err,
            DomainError::Invalid {
                field: "repos",
                reason: "repo names must be unique within a project",
            }
        );
        assert_eq!(project.repos(), &[]);
    }

    #[test]
    fn set_repos_accepts_valid_list() {
        let mut project = project();
        let id = project.id();
        project.set_repos(vec![repo(id, "main")]).unwrap();
        assert_eq!(project.repos().len(), 1);
        assert_eq!(project.repos()[0].name().as_str(), "main");
    }

    #[test]
    fn set_root_rejects_relative() {
        let mut project = project();
        let err = project.set_root(PathBuf::from("relative")).unwrap_err();
        assert_eq!(
            err,
            DomainError::Invalid {
                field: "root",
                reason: "must be an absolute path",
            }
        );
        project.set_root(PathBuf::from("/abs/root")).unwrap();
        assert_eq!(project.root(), Path::new("/abs/root"));
    }
}
