//! Vault slots for secret values that agents propose and the user has not decided on yet.

use super::checks::require_scope;
use super::service::SecretsService;
use crate::AppResult;
use kas_domain::{
    PendingSecretId, ProjectId, Secret, SecretEnv, SecretKey, SecretName, SecretScope, SecretValue,
};

impl SecretsService {
    /// Stores a proposed value under a fresh pending slot.
    ///
    /// # Errors
    /// Vault failures.
    pub(crate) fn stash_pending(&self, value: SecretValue) -> AppResult<PendingSecretId> {
        let slot = PendingSecretId::from_uuid(self.deps.ids.next_uuid());
        self.store.set(&SecretKey::pending(slot), value)?;
        Ok(slot)
    }

    /// The value in `slot`, if it is still there.
    ///
    /// # Errors
    /// Vault failures.
    pub(crate) fn pending_value(&self, slot: PendingSecretId) -> AppResult<Option<SecretValue>> {
        self.store.get_loaded(&SecretKey::pending(slot))
    }

    /// Replaces the value in `slot`.
    ///
    /// # Errors
    /// Vault failures.
    pub(crate) fn put_pending(&self, slot: PendingSecretId, value: SecretValue) -> AppResult<()> {
        self.store.set(&SecretKey::pending(slot), value)
    }

    /// Deletes `slot`. A missing slot succeeds.
    ///
    /// # Errors
    /// Vault failures.
    pub(crate) fn drop_pending(&self, slot: PendingSecretId) -> AppResult<()> {
        self.store.delete(&SecretKey::pending(slot))
    }

    /// The stored secret with the same scope, env and name, after checking the scope exists.
    ///
    /// # Errors
    /// Missing project or repo, or storage failures.
    pub(crate) async fn find_same(
        &self,
        project: ProjectId,
        scope: SecretScope,
        env: &SecretEnv,
        name: &SecretName,
    ) -> AppResult<Option<Secret>> {
        let loaded = self.require_project(project).await?;
        require_scope(&loaded, scope)?;
        let items = self.secrets().list_by_project(project).await?;
        Ok(items
            .into_iter()
            .find(|secret| secret.scope() == scope && secret.env() == env && secret.name() == name))
    }

    /// Marks the project's redactor stale so pending values join or leave it.
    pub(crate) fn refresh_redaction(&self, project: ProjectId) {
        if let Some(redaction) = self.deps.redaction.get() {
            redaction.mark_stale(project);
        }
    }
}
