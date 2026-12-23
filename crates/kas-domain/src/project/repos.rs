//! Primary-repo and role lookups on a [`Project`].

use super::Project;
use crate::{DomainError, Repo, RepoAccess, RepoId, RoleName};

impl Project {
    /// The flagged primary repo, or the first repo in list order.
    #[must_use]
    pub fn primary_repo(&self) -> Option<&Repo> {
        self.repos()
            .iter()
            .find(|repo| repo.is_primary())
            .or_else(|| self.repos().first())
    }

    /// Flags `repo` as primary and clears the flag on every other repo.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `repo` is not in this project.
    pub fn set_primary_repo(&mut self, repo: RepoId) -> Result<(), DomainError> {
        if !self.repos().iter().any(|item| item.id() == repo) {
            return Err(DomainError::Invalid {
                field: "repo",
                reason: "unknown repository",
            });
        }
        for item in self.repos_mut() {
            item.set_primary(item.id() == repo);
        }
        Ok(())
    }

    /// Repos whose roles contain `role`. None match → `[primary]`. Primary is first when present.
    #[must_use]
    pub fn repos_for_role(&self, role: &RoleName) -> Vec<&Repo> {
        let mut matched: Vec<&Repo> = self
            .repos()
            .iter()
            .filter(|repo| repo.roles().iter().any(|item| item == role))
            .collect();
        if matched.is_empty() {
            return self.primary_repo().into_iter().collect();
        }
        if let Some(primary) = self.primary_repo()
            && let Some(index) = matched.iter().position(|repo| repo.id() == primary.id())
        {
            let flagged = matched.remove(index);
            matched.insert(0, flagged);
        }
        matched
    }

    /// Repos `role` may only read: its Read repos minus those it already gets via [`Self::repos_for_role`].
    #[must_use]
    pub fn read_repos_for_role(&self, role: &RoleName) -> Vec<&Repo> {
        let assigned = self.repos_for_role(role);
        self.repos()
            .iter()
            .filter(|repo| repo.access_of(role) == RepoAccess::Read)
            .filter(|repo| assigned.iter().all(|item| item.id() != repo.id()))
            .collect()
    }

    /// First repo of [`Self::repos_for_role`].
    #[must_use]
    pub fn agent_primary_repo(&self, role: &RoleName) -> Option<&Repo> {
        self.repos_for_role(role).into_iter().next()
    }

    /// Repo whose slug equals `name`.
    #[must_use]
    pub fn repo_by_name(&self, name: &str) -> Option<&Repo> {
        self.repos()
            .iter()
            .find(|repo| repo.name().as_str() == name)
    }
}
