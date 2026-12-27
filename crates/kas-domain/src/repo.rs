//! Repository attached to a project.

mod access;
pub use access::RepoAccess;

use crate::merge::{MergeCheck, validate_merge_checks};
use crate::{DomainError, ProjectId, RepoId, RepoName, RoleName};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A git repository belonging to a [`crate::Project`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repo {
    id: RepoId,
    project_id: ProjectId,
    name: RepoName,
    path: PathBuf,
    default_branch: String,
    remote: Option<String>,
    roles: Vec<RoleName>,
    /// Old JSON rows omit this field and load as not primary.
    #[serde(default)]
    primary: bool,
    /// Old JSON rows omit this field and load with no merge checks.
    #[serde(default)]
    merge_checks: Vec<MergeCheck>,
    /// Roles with read-only access. Old JSON rows omit this field and load empty.
    #[serde(default)]
    readers: Vec<RoleName>,
    /// Roles explicitly refused. A role in none of the three lists never had a choice made.
    #[serde(default)]
    denied: Vec<RoleName>,
}

impl Repo {
    /// Validates path and default branch; dedupes `roles` preserving order.
    ///
    /// Does not check that `path` is a git working copy (I/O stays in the service).
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when path or default branch fail validation.
    pub fn new(
        id: RepoId,
        project_id: ProjectId,
        name: RepoName,
        path: PathBuf,
        default_branch: String,
        remote: Option<String>,
        roles: Vec<RoleName>,
    ) -> Result<Self, DomainError> {
        let path = take_normalized_path(path)?;
        let default_branch = take_default_branch(default_branch)?;
        Ok(Self {
            id,
            project_id,
            name,
            path,
            default_branch,
            remote,
            roles: dedupe_roles(roles),
            primary: false,
            merge_checks: Vec::new(),
            readers: Vec::new(),
            denied: Vec::new(),
        })
    }

    /// Repository identifier.
    #[must_use]
    pub fn id(&self) -> RepoId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub fn project_id(&self) -> ProjectId {
        self.project_id
    }

    /// Slug name within the project.
    #[must_use]
    pub fn name(&self) -> &RepoName {
        &self.name
    }

    /// Filesystem path of the working copy.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Default git branch name.
    #[must_use]
    pub fn default_branch(&self) -> &str {
        &self.default_branch
    }

    /// Optional remote URL.
    #[must_use]
    pub fn remote(&self) -> Option<&str> {
        self.remote.as_deref()
    }

    /// Roles assigned to this repository.
    #[must_use]
    pub fn roles(&self) -> &[RoleName] {
        &self.roles
    }

    /// Replaces roles, deduplicating while keeping first-seen order.
    pub fn set_roles(&mut self, roles: Vec<RoleName>) {
        self.roles = dedupe_roles(roles);
        let writers = &self.roles;
        self.readers.retain(|role| !writers.contains(role));
        self.denied.retain(|role| !writers.contains(role));
    }

    /// Whether this repository is the project's primary repo.
    #[must_use]
    pub fn is_primary(&self) -> bool {
        self.primary
    }

    /// Sets or clears the primary flag. [`crate::Project::set_primary_repo`] keeps exactly one.
    pub fn set_primary(&mut self, primary: bool) {
        self.primary = primary;
    }

    /// Sets or clears the remote URL.
    pub fn set_remote(&mut self, remote: Option<String>) {
        self.remote = remote;
    }

    /// Merge checks that opt this repository into the merge queue.
    #[must_use]
    pub fn merge_checks(&self) -> &[MergeCheck] {
        &self.merge_checks
    }

    /// Replaces merge checks after validating count and unique names.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the list is too long or names repeat.
    pub fn set_merge_checks(&mut self, checks: Vec<MergeCheck>) -> Result<(), DomainError> {
        validate_merge_checks(&checks)?;
        self.merge_checks = checks;
        Ok(())
    }

    /// Replaces the default branch after validation.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the branch name fails validation.
    pub fn set_default_branch(&mut self, branch: String) -> Result<(), DomainError> {
        self.default_branch = take_default_branch(branch)?;
        Ok(())
    }
}

fn take_normalized_path(path: PathBuf) -> Result<PathBuf, DomainError> {
    let text = path
        .into_os_string()
        .into_string()
        .map_err(|_| DomainError::Invalid {
            field: "path",
            reason: "must be valid UTF-8",
        })?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Invalid {
            field: "path",
            reason: "must not be empty",
        });
    }
    if trimmed.len() == text.len() {
        Ok(PathBuf::from(text))
    } else {
        Ok(PathBuf::from(trimmed))
    }
}

fn take_default_branch(branch: String) -> Result<String, DomainError> {
    let trimmed = branch.trim();
    let len = trimmed.chars().count();
    if len == 0 {
        return Err(DomainError::Invalid {
            field: "default_branch",
            reason: "must not be empty",
        });
    }
    if len > 200 {
        return Err(DomainError::Invalid {
            field: "default_branch",
            reason: "too long",
        });
    }
    if trimmed.chars().any(char::is_control) {
        return Err(DomainError::Invalid {
            field: "default_branch",
            reason: "must not contain control characters",
        });
    }
    if trimmed.len() == branch.len() {
        Ok(branch)
    } else {
        Ok(trimmed.to_owned())
    }
}

fn dedupe_roles(roles: Vec<RoleName>) -> Vec<RoleName> {
    let mut deduped = Vec::with_capacity(roles.len());
    for role in roles {
        if !deduped.contains(&role) {
            deduped.push(role);
        }
    }
    deduped
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn sample_ids() -> (RepoId, ProjectId) {
        (
            RepoId::from_uuid(Uuid::from_u128(1)),
            ProjectId::from_uuid(Uuid::from_u128(2)),
        )
    }

    #[test]
    fn rejects_empty_default_branch() {
        let (id, project_id) = sample_ids();
        let err = Repo::new(
            id,
            project_id,
            RepoName::new("main").unwrap(),
            PathBuf::from("/tmp/repo"),
            "   ".into(),
            None,
            Vec::new(),
        )
        .unwrap_err();
        assert_eq!(
            err,
            DomainError::Invalid {
                field: "default_branch",
                reason: "must not be empty",
            }
        );
    }

    #[test]
    fn roles_dedupe_preserves_order() {
        let (id, project_id) = sample_ids();
        let core = RoleName::new("core").unwrap();
        let ui = RoleName::new("ui").unwrap();
        let repo = Repo::new(
            id,
            project_id,
            RepoName::new("main").unwrap(),
            PathBuf::from("/tmp/repo"),
            "main".into(),
            None,
            vec![core.clone(), ui.clone(), core.clone()],
        )
        .unwrap();
        assert_eq!(repo.roles(), &[core, ui]);
    }

    #[test]
    fn set_default_branch_rejects_control_chars() {
        let (id, project_id) = sample_ids();
        let mut repo = Repo::new(
            id,
            project_id,
            RepoName::new("main").unwrap(),
            PathBuf::from("/tmp/repo"),
            "main".into(),
            None,
            Vec::new(),
        )
        .unwrap();
        let err = repo.set_default_branch("bad\nbranch".into()).unwrap_err();
        assert!(matches!(
            err,
            DomainError::Invalid {
                field: "default_branch",
                ..
            }
        ));
    }

    #[test]
    fn old_json_without_primary_loads() {
        let (id, project_id) = sample_ids();
        let json = format!(
            r#"{{"id":"{id}","project_id":"{project_id}","name":"main","path":"/tmp/repo","default_branch":"main","remote":null,"roles":[]}}"#
        );
        let repo: Repo = serde_json::from_str(&json).unwrap();
        assert!(!repo.is_primary());
        assert_eq!(repo.name().as_str(), "main");
        assert_eq!(repo.merge_checks(), []);
    }
}
