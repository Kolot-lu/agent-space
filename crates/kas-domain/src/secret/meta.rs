//! Secret metadata. Values live in the vault, never on this type.

use super::SecretKey;
use super::names::{SecretEnv, SecretName};
use crate::{DomainError, ProjectId, RepoId, RoleFilter, SecretId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

const DESCRIPTION_MAX_CHARS: usize = 300;

/// Where a secret applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SecretScope {
    /// Visible to the whole project.
    Project,
    /// Bound to one repository of the project.
    Repo {
        /// Repository the secret belongs to.
        repo: RepoId,
    },
}

/// Secret metadata. The value is never part of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Secret {
    id: SecretId,
    project: ProjectId,
    name: SecretName,
    description: String,
    scope: SecretScope,
    env: SecretEnv,
    #[serde(default)]
    roles: RoleFilter,
    /// Import path `<repo>/<relative>`; absent for manually created secrets.
    #[serde(default)]
    source: Option<String>,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

impl Secret {
    /// Builds metadata after validating the description.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the description is too long.
    pub fn new(
        id: SecretId,
        project: ProjectId,
        name: SecretName,
        description: String,
        scope: SecretScope,
        env: SecretEnv,
        at: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        Ok(Self {
            id,
            project,
            name,
            description: normalize_description(description)?,
            scope,
            env,
            roles: RoleFilter::All,
            source: None,
            created_at: at,
            updated_at: at,
        })
    }

    /// Records the `.env` path this secret was imported from.
    pub fn set_source(&mut self, source: Option<String>) {
        self.source = source.filter(|text| !text.is_empty());
    }

    /// Replaces who may use this secret and bumps `updated_at`.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when `roles` is an empty list.
    pub fn set_roles(&mut self, roles: RoleFilter, at: OffsetDateTime) -> Result<(), DomainError> {
        self.roles = RoleFilter::new(roles)?;
        self.updated_at = at;
        Ok(())
    }

    /// Replaces the description and bumps `updated_at`.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when the description is too long.
    pub fn set_description(
        &mut self,
        description: String,
        at: OffsetDateTime,
    ) -> Result<(), DomainError> {
        self.description = normalize_description(description)?;
        self.updated_at = at;
        Ok(())
    }

    /// Marks the value as replaced.
    pub fn touch(&mut self, at: OffsetDateTime) {
        self.updated_at = at;
    }

    /// Vault key for this secret (`secret.<uuid>`).
    #[must_use]
    pub fn key(&self) -> SecretKey {
        SecretKey::for_secret(self.id)
    }

    /// Secret identifier.
    #[must_use]
    pub const fn id(&self) -> SecretId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub const fn project(&self) -> ProjectId {
        self.project
    }

    /// Env-var style name.
    #[must_use]
    pub fn name(&self) -> &SecretName {
        &self.name
    }

    /// Short description shown to agents.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Project or repo scope.
    #[must_use]
    pub const fn scope(&self) -> SecretScope {
        self.scope
    }

    /// Environment label.
    #[must_use]
    pub fn env(&self) -> &SecretEnv {
        &self.env
    }

    /// Roles allowed to use this secret.
    #[must_use]
    pub fn roles(&self) -> &RoleFilter {
        &self.roles
    }

    /// Import source path, when the secret came from an `.env*` file.
    #[must_use]
    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }

    /// Creation time.
    #[must_use]
    pub const fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    /// Last metadata or value change.
    #[must_use]
    pub const fn updated_at(&self) -> OffsetDateTime {
        self.updated_at
    }
}

/// Trims a secret description and checks its length, as [`Secret::new`] does.
///
/// # Errors
/// Returns [`DomainError::Invalid`] when the description is too long.
pub fn normalize_description(mut description: String) -> Result<String, DomainError> {
    let start = description.len() - description.trim_start().len();
    if start > 0 {
        description.replace_range(..start, "");
    }
    description.truncate(description.trim_end().len());
    if description.chars().count() > DESCRIPTION_MAX_CHARS {
        return Err(DomainError::Invalid {
            field: "secret description",
            reason: "too long",
        });
    }
    Ok(description)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn sample() -> Secret {
        Secret::new(
            SecretId::from_uuid(Uuid::from_u128(1)),
            ProjectId::from_uuid(Uuid::from_u128(2)),
            SecretName::new("DATABASE_URL").expect("name"),
            "  postgres for tests  ".into(),
            SecretScope::Project,
            SecretEnv::default_env(),
            OffsetDateTime::UNIX_EPOCH,
        )
        .expect("secret")
    }

    #[test]
    fn description_is_trimmed_and_capped() {
        let secret = sample();
        assert_eq!(secret.description(), "postgres for tests");
        assert_eq!(secret.key().as_str(), format!("secret.{}", secret.id()));
        assert!(
            Secret::new(
                secret.id(),
                secret.project(),
                secret.name().clone(),
                "x".repeat(301),
                SecretScope::Project,
                SecretEnv::default_env(),
                OffsetDateTime::UNIX_EPOCH,
            )
            .is_err()
        );
    }

    #[test]
    fn json_without_roles_loads_as_all() {
        let secret = sample();
        let mut value = serde_json::to_value(&secret).expect("json");
        value.as_object_mut().expect("object").remove("roles");
        let loaded: Secret = serde_json::from_value(value).expect("legacy");
        assert_eq!(loaded.roles(), &crate::RoleFilter::All);
    }

    #[test]
    fn empty_description_is_allowed() {
        let mut secret = sample();
        secret
            .set_description("   ".into(), OffsetDateTime::UNIX_EPOCH)
            .expect("empty after trim");
        assert_eq!(secret.description(), "");
    }

    #[test]
    fn json_without_source_loads_as_none() {
        let secret = sample();
        let mut value = serde_json::to_value(&secret).expect("json");
        value.as_object_mut().expect("object").remove("source");
        let loaded: Secret = serde_json::from_value(value).expect("legacy");
        assert_eq!(loaded.source(), None);
    }

    #[test]
    fn set_source_drops_empty() {
        let mut secret = sample();
        secret.set_source(Some("backend/.env".into()));
        assert_eq!(secret.source(), Some("backend/.env"));
        secret.set_source(Some(String::new()));
        assert_eq!(secret.source(), None);
    }
}
