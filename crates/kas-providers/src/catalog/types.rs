//! Model catalog types and in-memory cache.

use kas_domain::{ModelId, ProviderId, ReasoningEffort};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Where a catalog came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalogSource {
    /// Built-in list on the provider profile.
    Fallback,
    /// Parsed from recorded / discovered CLI or ACP output.
    Discovered,
}

/// One selectable model in a provider catalog.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ModelCatalogEntry {
    /// Model id as used for ACP `session/set_config_option` / spawn (`ModelChoice.model`).
    id: ModelId,
    /// Optional reasoning-effort values supported for this model (empty when unused).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    reasoning_efforts: Vec<ReasoningEffort>,
}

impl ModelCatalogEntry {
    /// Builds an entry with no reasoning efforts.
    #[must_use]
    pub fn new(id: ModelId) -> Self {
        Self {
            id,
            reasoning_efforts: Vec::new(),
        }
    }

    /// Builds an entry with optional reasoning efforts.
    #[must_use]
    pub fn with_reasoning_efforts(mut self, efforts: Vec<ReasoningEffort>) -> Self {
        self.reasoning_efforts = efforts;
        self
    }

    /// Model identifier.
    #[must_use]
    pub fn id(&self) -> &ModelId {
        &self.id
    }

    /// Reasoning efforts advertised for this model (may be empty).
    #[must_use]
    pub fn reasoning_efforts(&self) -> &[ReasoningEffort] {
        &self.reasoning_efforts
    }
}

/// Catalog of models for one provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelCatalog {
    provider: ProviderId,
    models: Vec<ModelCatalogEntry>,
    source: CatalogSource,
}

impl ModelCatalog {
    /// Builds a fallback catalog from profile data.
    #[must_use]
    pub fn fallback(provider: ProviderId, models: Vec<ModelCatalogEntry>) -> Self {
        Self {
            provider,
            models,
            source: CatalogSource::Fallback,
        }
    }

    /// Builds a discovered catalog (from fixtures / future CLI parse).
    #[must_use]
    pub fn discovered(provider: ProviderId, models: Vec<ModelCatalogEntry>) -> Self {
        Self {
            provider,
            models,
            source: CatalogSource::Discovered,
        }
    }

    /// Provider this catalog belongs to.
    #[must_use]
    pub fn provider(&self) -> &ProviderId {
        &self.provider
    }

    /// Entries in catalog order.
    #[must_use]
    pub fn models(&self) -> &[ModelCatalogEntry] {
        &self.models
    }

    /// Whether this list is the static fallback or discovered data.
    #[must_use]
    pub fn source(&self) -> CatalogSource {
        self.source
    }
}

/// In-memory catalog cache keyed by provider (persistence comes later).
#[derive(Debug, Clone, Default)]
pub struct ModelCatalogCache {
    by_provider: HashMap<ProviderId, ModelCatalog>,
}

impl ModelCatalogCache {
    /// Empty cache.
    #[must_use]
    pub fn new() -> Self {
        Self {
            by_provider: HashMap::new(),
        }
    }

    /// Returns a cached catalog when present.
    #[must_use]
    pub fn get(&self, provider: &ProviderId) -> Option<&ModelCatalog> {
        self.by_provider.get(provider)
    }

    /// Inserts or replaces a catalog for a provider.
    pub fn insert(&mut self, catalog: ModelCatalog) {
        self.by_provider.insert(catalog.provider().clone(), catalog);
    }

    /// Removes a cached catalog.
    pub fn remove(&mut self, provider: &ProviderId) -> Option<ModelCatalog> {
        self.by_provider.remove(provider)
    }

    /// Clears all cached catalogs.
    pub fn clear(&mut self) {
        self.by_provider.clear();
    }
}

/// Stable summary for snapshots: provider, source, model ids and efforts as strings.
#[must_use]
pub fn catalog_snapshot(catalog: &ModelCatalog) -> serde_json::Value {
    serde_json::json!({
        "provider": catalog.provider().as_str(),
        "source": catalog.source(),
        "models": catalog.models().iter().map(|entry| {
            serde_json::json!({
                "id": entry.id().as_str(),
                "reasoning_efforts": entry
                    .reasoning_efforts()
                    .iter()
                    .map(ReasoningEffort::as_str)
                    .collect::<Vec<_>>(),
            })
        }).collect::<Vec<_>>(),
    })
}
