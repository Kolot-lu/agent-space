//! User and changeset mutations of repo roles and the primary flag.

use super::ProjectService;
use crate::{AppError, AppResult};
use kas_domain::{Project, ProjectId, RepoId, RoleName};

impl ProjectService {
    /// Replaces the roles of one repository.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the project or repo is missing, or storage failures.
    pub async fn set_repo_roles(
        &self,
        project: ProjectId,
        repo: RepoId,
        roles: Vec<RoleName>,
    ) -> AppResult<Project> {
        let mut loaded = self.get(project).await?;
        let mut repos = loaded.repos().to_vec();
        let Some(target) = repos.iter_mut().find(|item| item.id() == repo) else {
            return Err(repo_missing(repo));
        };
        target.set_roles(roles);
        loaded.set_repos(repos)?;
        self.save_and_publish(loaded).await
    }

    /// Makes `repo` the project's primary repository.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the project or repo is missing, domain errors, or storage failures.
    pub async fn set_primary_repo(&self, project: ProjectId, repo: RepoId) -> AppResult<Project> {
        let mut loaded = self.get(project).await?;
        if loaded.repos().iter().all(|item| item.id() != repo) {
            return Err(repo_missing(repo));
        }
        loaded.set_primary_repo(repo)?;
        self.save_and_publish(loaded).await
    }
}

fn repo_missing(repo: RepoId) -> AppError {
    AppError::NotFound {
        entity: "repo",
        id: repo.to_string(),
    }
}
