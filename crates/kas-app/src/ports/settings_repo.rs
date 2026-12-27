//! Persistence port for model settings, command limits and resource settings.

use crate::AppResult;
use crate::ports::{CommandLimits, SessionPolicy, StoredResources};
use kas_domain::{ModelChoice, ModelDefaults, ProjectId, ProviderId, RoleName};
use std::path::Path;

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
    /// Chosen provider CLI path, one row per provider.
    pub provider_binaries: Vec<(ProviderId, std::path::PathBuf)>,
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

    /// Returns the chosen CLI path for `provider`, if the user picked one.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn provider_binary(&self, provider: &ProviderId)
    -> AppResult<Option<std::path::PathBuf>>;

    /// Upserts the chosen CLI path for `provider`.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_provider_binary(&self, provider: &ProviderId, path: &Path) -> AppResult<()>;

    /// Clears the chosen CLI path for `provider`. Missing rows succeed.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn clear_provider_binary(&self, provider: &ProviderId) -> AppResult<()>;

    /// Loads persisted command admission / memory-guard limits, if any.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn load_command_limits(&self) -> AppResult<Option<CommandLimits>>;

    /// Upserts per-device command admission / memory-guard limits.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_command_limits(&self, limits: &CommandLimits) -> AppResult<()>;

    /// Loads persisted device profile and limits mode.
    ///
    /// A stored command-limits row with no resources row loads as [`crate::ports::LimitsMode::Manual`].
    /// Neither row loads as [`crate::ports::LimitsMode::Auto`] with no profile override.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn load_resources(&self) -> AppResult<StoredResources>;

    /// Upserts the device profile override and limits mode.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_resources(&self, resources: &StoredResources) -> AppResult<()>;

    /// Loads how many daily backups to keep, if persisted.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn load_backup_keep_daily(&self) -> AppResult<Option<u32>>;

    /// Upserts how many daily backups to keep.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_backup_keep_daily(&self, keep: u32) -> AppResult<()>;

    /// The user's budget for build output in agent worktrees; `None` means the default.
    ///
    /// # Errors
    /// Storage failures.
    async fn load_build_budget(&self) -> AppResult<Option<u64>>;

    /// Saves the build output budget, or returns to the default with `None`.
    ///
    /// # Errors
    /// Storage failures.
    async fn save_build_budget(&self, bytes: Option<u64>) -> AppResult<()>;

    /// Loads the agent session policy, if persisted.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn load_session_policy(&self) -> AppResult<Option<SessionPolicy>>;

    /// Upserts the agent session policy.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save_session_policy(&self, policy: &SessionPolicy) -> AppResult<()>;
}
