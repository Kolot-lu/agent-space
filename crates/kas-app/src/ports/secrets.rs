//! Secret metadata persistence.

use crate::AppResult;
use kas_domain::{ProjectId, Secret, SecretId, SecretUse};

/// Persists secret metadata. Values live in [`super::SecretStore`].
#[async_trait::async_trait]
pub trait SecretRepo: Send + Sync {
    /// Inserts or replaces metadata for `secret.id`.
    ///
    /// # Errors
    /// Returns storage failures.
    async fn save(&self, secret: &Secret) -> AppResult<()>;

    /// Loads one secret by id.
    ///
    /// # Errors
    /// Returns storage failures.
    async fn get(&self, id: SecretId) -> AppResult<Option<Secret>>;

    /// Lists a project's secrets ordered by name, then env.
    ///
    /// # Errors
    /// Returns storage failures.
    async fn list_by_project(&self, project: ProjectId) -> AppResult<Vec<Secret>>;

    /// Deletes metadata. Missing ids succeed.
    ///
    /// # Errors
    /// Returns storage failures.
    async fn delete(&self, id: SecretId) -> AppResult<()>;

    /// Records one injection audit row.
    ///
    /// # Errors
    /// Returns storage failures.
    async fn record_use(&self, used: &SecretUse) -> AppResult<()>;

    /// Newest injection rows of `project`, capped at `limit`.
    ///
    /// # Errors
    /// Returns storage failures.
    async fn list_uses(&self, project: ProjectId, limit: usize) -> AppResult<Vec<SecretUse>>;
}
