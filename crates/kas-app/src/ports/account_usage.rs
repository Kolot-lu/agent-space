//! Persistence for the latest account-usage snapshot per provider.

use crate::AppResult;
use kas_domain::{AccountUsage, ProviderId};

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

/// Reads a provider's account usage without a running agent session.
#[async_trait::async_trait]
pub trait AccountUsageProbe: Send + Sync {
    /// Starts the provider just long enough to ask for its quota, then stops it.
    ///
    /// `Ok(None)` when the provider reports no quota (nothing to store).
    ///
    /// # Errors
    /// Returns provider or runtime failures; the caller backs off and retries later.
    async fn read(&self, provider: &ProviderId) -> AppResult<Option<AccountUsage>>;
}

/// Providers whose account may be asked for usage (installed and signed in).
#[async_trait::async_trait]
pub trait ConnectedProviders: Send + Sync {
    /// Ids of providers that are ready right now.
    async fn connected(&self) -> Vec<ProviderId>;
}
