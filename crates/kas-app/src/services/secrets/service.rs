//! Secret metadata use cases and vault value storage.

use super::checks::{matches_filters, require_repo, require_scope};
use super::presence::UnavailablePresence;
use super::types::NewSecret;
use crate::ports::{SecretRepo, SecretStore, UserPresence};
use crate::{AppError, AppEvent, AppResult, Deps, ProjectScope};
use kas_domain::{
    AgentId, Project, ProjectId, RepoId, RoleFilter, RoleName, Secret, SecretEnv, SecretId,
    SecretValue,
};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

/// Lists, stores and deletes project secrets. Values stay in [`SecretStore`].
#[derive(Clone)]
pub struct SecretsService {
    pub(super) deps: Deps,
    secrets: Arc<dyn SecretRepo>,
    pub(super) store: Arc<dyn SecretStore>,
    pub(super) presence: Arc<dyn UserPresence>,
    pub(super) once_grants: Arc<Mutex<HashSet<(AgentId, SecretId)>>>,
}

impl SecretsService {
    /// Builds a service over shared deps, metadata and the vault.
    #[must_use]
    pub fn new(deps: Deps, secrets: Arc<dyn SecretRepo>, store: Arc<dyn SecretStore>) -> Self {
        Self {
            deps,
            secrets,
            store,
            presence: Arc::new(UnavailablePresence),
            once_grants: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    /// Metadata repo used by resolve.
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
            let key = secret.key();
            self.vault(move |store| store.set(&key, next)).await?;
            secret.touch(now);
        }
        self.secrets.save(&secret).await?;
        self.publish(secret.project());
        Ok(secret)
    }

    /// Replaces the vault value. Affected running commands are listed by the command service.
    ///
    /// # Errors
    /// Returns not-found, domain, or storage failures.
    pub async fn rotate(
        &self,
        scope: ProjectScope,
        id: SecretId,
        value: SecretValue,
    ) -> AppResult<Secret> {
        self.update(scope, id, None, Some(value)).await
    }

    /// Deletes metadata and the vault value.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] when the secret is missing, or storage failures.
    pub async fn delete(&self, scope: ProjectScope, id: SecretId) -> AppResult<()> {
        let secret = scope.check(self.require_secret(id).await?)?;
        let key = secret.key();
        self.vault(move |store| store.delete(&key)).await?;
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
            let key = secret.key();
            self.vault(move |store| store.delete(&key)).await?;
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
        self.read_value(&secret).await
    }

    /// Vault value of `secret`. A value read from a legacy per-key keychain item (moved into
    /// the vault bundle by this read) marks the project's redaction cache stale, because the
    /// cache only reads already loaded values.
    pub(super) async fn read_value(&self, secret: &Secret) -> AppResult<Option<SecretValue>> {
        let key = secret.key();
        let (value, moved) = self
            .vault(move |store| match store.get_loaded(&key)? {
                Some(value) => Ok((Some(value), false)),
                None => store.get(&key).map(|value| (value, true)),
            })
            .await?;
        if moved
            && value.is_some()
            && let Some(redaction) = self.deps.redaction.get()
        {
            redaction.mark_stale(secret.project());
        }
        Ok(value)
    }

    /// Runs one vault call off the async workers.
    pub(super) async fn vault<T, F>(&self, op: F) -> AppResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&dyn SecretStore) -> AppResult<T> + Send + 'static,
    {
        super::off_worker(&self.store, op).await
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

    pub(super) fn publish(&self, project: ProjectId) {
        if let Some(redaction) = self.deps.redaction.get() {
            redaction.mark_stale(project);
        }
        self.deps.bus.publish(AppEvent::SecretsChanged { project });
    }
}
