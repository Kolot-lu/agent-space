//! Project aggregate root.

use crate::{DomainError, ProjectId, ProjectName, Repo};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// A project that groups agents, tasks and related configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    id: ProjectId,
    name: ProjectName,
    created_at: OffsetDateTime,
    repos: Vec<Repo>,
}

impl Project {
    /// Creates a project with the given identity and creation time and no repos.
    #[must_use]
    pub fn new(id: ProjectId, name: ProjectName, created_at: OffsetDateTime) -> Self {
        Self {
            id,
            name,
            created_at,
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
    use std::path::PathBuf;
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
}
