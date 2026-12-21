//! Secret metadata use cases and vault value storage.

use super::types::NewSecret;
use crate::ports::{SecretRepo, SecretStore};
use crate::{AppError, AppEvent, AppResult, Deps, ProjectScope};
use kas_domain::{
    Project, ProjectId, RepoId, RoleFilter, RoleName, Secret, SecretEnv, SecretId, SecretScope,
    SecretValue,
};
use std::sync::Arc;

/// Lists, stores and deletes project secrets. Values stay in [`SecretStore`].
#[derive(Clone)]
pub struct SecretsService {
    pub(super) deps: Deps,
    secrets: Arc<dyn SecretRepo>,
    env_files: Arc<dyn crate::ports::EnvFiles>,
    pub(super) store: Arc<dyn SecretStore>,
}

impl SecretsService {
    /// Builds a service over shared deps, metadata, `.env*` files and the vault.
    #[must_use]
    pub fn new(
        deps: Deps,
        secrets: Arc<dyn SecretRepo>,
        env_files: Arc<dyn crate::ports::EnvFiles>,
        store: Arc<dyn SecretStore>,
    ) -> Self {
        Self {
            deps,
            secrets,
            env_files,
            store,
        }
    }

    /// Env-files port used by scan and import.
    pub(super) fn env_files(&self) -> &dyn crate::ports::EnvFiles {
        self.env_files.as_ref()
    }

    /// Metadata repo used by scan, import and resolve.
    pub(super) fn secrets(&self) -> &dyn SecretRepo {
        self.secrets.as_ref()
    }

    /// Whether `role` may use at least one secret of `project`.
    ///
    /// # Errors
    /// Missing project or storage failures.
    pub async fn role_may_use_any(&self, project: ProjectId, role: &RoleName) -> AppResult<bool> {
        let items = self.list(project, None, None).await?;
        Ok(items.iter().any(|secret| secret.roles().matches(role)))
    }

    /// Lists secrets. A repo filter includes that repo's secrets and project-scoped ones.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the project is missing, or storage failures.
    pub async fn list(
        &self,
        project: ProjectId,
        repo: Option<RepoId>,
        env: Option<SecretEnv>,
    ) -> AppResult<Vec<Secret>> {
        let loaded = self.require_project(project).await?;
        if let Some(repo_id) = repo {
            require_repo(&loaded, repo_id)?;
        }
        let mut items = self.secrets.list_by_project(project).await?;
        items.retain(|secret| matches_filters(secret, repo, env.as_ref()));
        Ok(items)
    }

    /// Creates a secret. Duplicate `(project, scope, env, name)` → [`AppError::AlreadyExists`].
    ///
    /// # Errors
    /// Returns not-found, already-exists, validation, or storage failures.
    pub async fn create(
        &self,
        project: ProjectId,
        new: NewSecret,
        value: SecretValue,
    ) -> AppResult<Secret> {
        let loaded = self.require_project(project).await?;
        require_scope(&loaded, new.scope)?;
        self.ensure_unique(project, new.scope, &new.env, &new.name)
            .await?;
        let now = self.deps.clock.now();
        let mut secret = Secret::new(
            SecretId::from_uuid(self.deps.ids.next_uuid()),
            project,
            new.name,
            new.description,
            new.scope,
            new.env,
            now,
        )
        .map_err(AppError::from)?;
        if let Some(roles) = new.roles {
            secret.set_roles(roles, now).map_err(AppError::from)?;
        }
        self.persist_new(&secret, value).await?;
        self.publish(project);
        Ok(secret)
    }

    /// Replaces who may use a secret.
    ///
    /// # Errors
    /// Returns not-found, domain, or storage failures.
    pub async fn set_roles(
        &self,
        scope: ProjectScope,
        id: SecretId,
        roles: RoleFilter,
    ) -> AppResult<Secret> {
        let mut secret = scope.check(self.require_secret(id).await?)?;
        secret
            .set_roles(roles, self.deps.clock.now())
            .map_err(AppError::from)?;
        self.secrets.save(&secret).await?;
        self.publish(secret.project());
        Ok(secret)
    }

    /// Updates description and/or vault value.
    ///
    /// # Errors
    /// Returns not-found, domain, or storage failures.
    pub async fn update(
        &self,
        scope: ProjectScope,
        id: SecretId,
        description: Option<String>,
        value: Option<SecretValue>,
    ) -> AppResult<Secret> {
        let mut secret = scope.check(self.require_secret(id).await?)?;
        let now = self.deps.clock.now();
        if let Some(text) = description {
            secret.set_description(text, now).map_err(AppError::from)?;
        }
        if let Some(next) = value {
            self.store.set(&secret.key(), next)?;
            secret.touch(now);
        }
        self.secrets.save(&secret).await?;
        self.publish(secret.project());
        Ok(secret)
    }

    /// Deletes metadata and the vault value.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the secret is missing, or storage failures.
    pub async fn delete(&self, scope: ProjectScope, id: SecretId) -> AppResult<()> {
        let secret = scope.check(self.require_secret(id).await?)?;
        self.store.delete(&secret.key())?;
        self.secrets.delete(id).await?;
        self.publish(secret.project());
        Ok(())
    }

    /// Removes every secret of a project, including vault values.
    ///
    /// # Errors
    /// Returns storage failures.
    pub async fn delete_project_secrets(&self, project: ProjectId) -> AppResult<()> {
        let items = self.secrets.list_by_project(project).await?;
        if items.is_empty() {
            return Ok(());
        }
        for secret in &items {
            self.store.delete(&secret.key())?;
            self.secrets.delete(secret.id()).await?;
        }
        self.publish(project);
        Ok(())
    }

    pub(super) async fn require_project(&self, id: ProjectId) -> AppResult<Project> {
        self.deps
            .projects
            .get(id)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "project",
                id: id.to_string(),
            })
    }

    /// Reads one vault value. The only place services resolve secret ids to values.
    ///
    /// # Errors
    /// Returns storage failures. Missing metadata or a foreign project yields `Ok(None)`.
    pub(crate) async fn resolve_value(
        &self,
        project: ProjectId,
        id: SecretId,
    ) -> AppResult<Option<SecretValue>> {
        let Some(secret) = self.secrets.get(id).await? else {
            return Ok(None);
        };
        if secret.project() != project {
            return Ok(None);
        }
        self.store.get(&secret.key())
    }

    /// Secret metadata by id, without the vault value.
    ///
    /// # Errors
    /// Returns storage failures.
    pub async fn secret_meta(&self, id: SecretId) -> AppResult<Option<Secret>> {
        self.secrets.get(id).await
    }

    pub(super) async fn require_secret(&self, id: SecretId) -> AppResult<Secret> {
        self.secrets
            .get(id)
            .await?
            .ok_or_else(|| AppError::NotFound {
                entity: "secret",
                id: id.to_string(),
            })
    }

    pub(super) async fn ensure_unique(
        &self,
        project: ProjectId,
        scope: SecretScope,
        env: &SecretEnv,
        name: &kas_domain::SecretName,
    ) -> AppResult<()> {
        let items = self.secrets.list_by_project(project).await?;
        if items
            .iter()
            .any(|secret| secret.scope() == scope && secret.env() == env && secret.name() == name)
        {
            return Err(AppError::AlreadyExists {
                entity: "secret",
                id: name.to_string(),
            });
        }
        Ok(())
    }

    pub(super) async fn persist_new(&self, secret: &Secret, value: SecretValue) -> AppResult<()> {
        self.store.set(&secret.key(), value)?;
        if let Err(err) = self.secrets.save(secret).await {
            let _ = self.store.delete(&secret.key());
            return Err(err);
        }
        Ok(())
    }

    pub(super) fn publish(&self, project: ProjectId) {
        if let Some(redaction) = self.deps.redaction.get() {
            redaction.mark_stale(project);
        }
        self.deps.bus.publish(AppEvent::SecretsChanged { project });
    }
}

pub(super) fn require_repo(project: &Project, repo: RepoId) -> AppResult<()> {
    if project.repos().iter().any(|item| item.id() == repo) {
        Ok(())
    } else {
        Err(AppError::Validation(format!(
            "repo `{repo}` is not part of the project"
        )))
    }
}

pub(super) fn require_scope(project: &Project, scope: SecretScope) -> AppResult<()> {
    match scope {
        SecretScope::Project => Ok(()),
        SecretScope::Repo { repo } => require_repo(project, repo),
    }
}

fn matches_filters(secret: &Secret, repo: Option<RepoId>, env: Option<&SecretEnv>) -> bool {
    let scope_ok = match (repo, secret.scope()) {
        (None, _) | (Some(_), SecretScope::Project) => true,
        (Some(want), SecretScope::Repo { repo }) => repo == want,
    };
    let env_ok = env.is_none_or(|want| secret.env() == want);
    scope_ok && env_ok
}
