//! Persisted and live-discovered provider model catalogs.

use crate::ports::ModelOption;
use crate::{AppError, AppResult};
use kas_domain::ProviderId;
use time::OffsetDateTime;

/// Wall-clock instant used for catalog freshness (`Clock::now`).
pub type Timestamp = OffsetDateTime;

/// Where a catalog view came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelCatalogSource {
    /// Parsed from a live provider `session/new` and stored.
    Discovered,
    /// Static profile fallback (may be incomplete).
    Fallback,
}

/// One provider's stored model list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredModelCatalog {
    /// Provider this catalog belongs to.
    pub provider: ProviderId,
    /// Models discovered for the provider; never empty when stored.
    pub models: Vec<ModelOption>,
    /// Provider CLI version from setup status at discovery time.
    pub provider_version: Option<String>,
    /// When discovery succeeded.
    pub discovered_at: Timestamp,
}

impl StoredModelCatalog {
    /// Rejects empty model lists before persistence.
    ///
    /// # Errors
    /// Returns [`AppError::Storage`] when [`Self::models`] is empty.
    pub fn ensure_non_empty(&self) -> AppResult<()> {
        if self.models.is_empty() {
            return Err(AppError::Storage(
                "refusing to store an empty model catalog".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Loads and saves discovered model catalogs (SQLite in production).
#[async_trait::async_trait]
pub trait ModelCatalogRepo: Send + Sync {
    /// Returns the stored catalog for `provider`, if any.
    async fn load(&self, provider: &ProviderId) -> AppResult<Option<StoredModelCatalog>>;

    /// Inserts or replaces the catalog for `catalog.provider`.
    async fn save(&self, catalog: &StoredModelCatalog) -> AppResult<()>;
}

/// Discovers models from a provider process (`initialize` + `session/new` only).
#[async_trait::async_trait]
pub trait ModelDiscovery: Send + Sync {
    /// Runs discovery in an empty temp dir with no MCP and no prompt, then stops the process.
    ///
    /// Bounded by a 30 s timeout. An empty model list is [`crate::AppError::Provider`].
    async fn discover(&self, provider: &ProviderId) -> AppResult<Vec<ModelOption>>;
}
