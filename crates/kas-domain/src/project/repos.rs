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

    /// What `role` gets in `repo`: the choice made for it, else the default, which is Write
    /// on the primary repo for a role that writes nowhere and None everywhere else.
    #[must_use]
    pub fn access_for(&self, repo: &Repo, role: &RoleName) -> RepoAccess {
        repo.chosen_access(role)
            .unwrap_or_else(|| self.default_access(repo, role))
    }

    /// What `role` gets in `repo` once no choice is made for it there.
    #[must_use]
    pub fn default_access(&self, repo: &Repo, role: &RoleName) -> RepoAccess {
        let primary = self
            .primary_repo()
            .is_some_and(|item| item.id() == repo.id());
        let writes_elsewhere = self
            .repos()
            .iter()
            .any(|item| item.id() != repo.id() && item.roles().contains(role));
        if primary && !writes_elsewhere {
            RepoAccess::Write
        } else {
            RepoAccess::None
        }
    }

    /// Repos `role` gets a writable checkout of. Primary is first when present.
    #[must_use]
    pub fn repos_for_role(&self, role: &RoleName) -> Vec<&Repo> {
        self.repos_with(role, RepoAccess::Write)
    }

    /// Repos `role` may only read. Primary is first when present.
    #[must_use]
    pub fn read_repos_for_role(&self, role: &RoleName) -> Vec<&Repo> {
        self.repos_with(role, RepoAccess::Read)
    }

    fn repos_with(&self, role: &RoleName, access: RepoAccess) -> Vec<&Repo> {
        let mut matched: Vec<&Repo> = self
            .repos()
            .iter()
            .filter(|repo| self.access_for(repo, role) == access)
            .collect();
        if let Some(primary) = self.primary_repo()
            && let Some(index) = matched.iter().position(|repo| repo.id() == primary.id())
        {
            let flagged = matched.remove(index);
            matched.insert(0, flagged);
        }
        matched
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
