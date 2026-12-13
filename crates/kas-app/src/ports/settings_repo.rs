//! Persistence port for model settings.

use crate::AppResult;
use kas_domain::{ModelChoice, ModelDefaults, ProjectId, RoleName};

/// Every stored settings scope, as loaded at startup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoredSettings {
    /// Global defaults, if the user ever saved them.
    pub global: Option<ModelDefaults>,
    /// Per-project defaults.
    pub projects: Vec<(ProjectId, ModelDefaults)>,
    /// Per-project role overrides.
    pub roles: Vec<(ProjectId, RoleName, ModelChoice)>,
    /// Last model used per project (UI prefill).
    pub last_used: Vec<(ProjectId, ModelChoice)>,
}

/// Persists model settings. Every write is a single upsert or delete.
#[async_trait::async_trait]
pub trait SettingsRepo: Send + Sync {
    /// Loads every stored settings scope.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn load(&self) -> AppResult<StoredSettings>;

    /// Upserts the global coordinator/worker defaults.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_global(&self, defaults: &ModelDefaults) -> AppResult<()>;

    /// Upserts project defaults, or deletes them when `defaults` is `None`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_project(
        &self,
        project: ProjectId,
        defaults: Option<&ModelDefaults>,
    ) -> AppResult<()>;

    /// Upserts a role override, or deletes it when `choice` is `None`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_role(
        &self,
        project: ProjectId,
        role: &RoleName,
        choice: Option<&ModelChoice>,
    ) -> AppResult<()>;

    /// Upserts the last model used for a project.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_last_used(&self, project: ProjectId, choice: &ModelChoice) -> AppResult<()>;
}
