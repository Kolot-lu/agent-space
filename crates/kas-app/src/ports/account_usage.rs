//! Persistence for the latest account-usage snapshot per provider.

use crate::AppResult;
use kas_domain::AccountUsage;

/// Persistence for [`AccountUsage`] snapshots keyed by provider.
#[async_trait::async_trait]
pub trait AccountUsageRepo: Send + Sync {
    /// Upserts the latest snapshot for [`AccountUsage::provider`].
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn save(&self, usage: &AccountUsage) -> AppResult<()>;

    /// Lists every stored snapshot, sorted by provider id.
    ///
    /// # Errors
    /// Returns storage failures as [`crate::AppError::Storage`].
    async fn list(&self) -> AppResult<Vec<AccountUsage>>;
}
