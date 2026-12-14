//! Provider registry: lookup profiles by [`ProviderId`] and list model catalogs.

use crate::catalog::{ModelCatalog, ModelCatalogCache, parse_models_from_session_new};
use crate::error::{ProviderError, ProviderResult};
use crate::profile::ProviderProfile;
use crate::profiles::{check_claude, check_cursor};
use kas_app::ProviderHealth;
use kas_domain::ProviderId;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

/// Table of known provider profiles plus an in-memory model-catalog cache.
#[derive(Debug, Clone, Default)]
pub struct ProviderRegistry {
    profiles: HashMap<ProviderId, ProviderProfile>,
    catalog_cache: ModelCatalogCache,
}

impl ProviderRegistry {
    /// Empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            profiles: HashMap::new(),
            catalog_cache: ModelCatalogCache::new(),
        }
    }

    /// Registry with the built-in `claude` profile (resolves `claude-agent-acp` at call time).
    ///
    /// # Errors
    /// Returns [`ProviderError`] when the Claude profile cannot be built.
    pub fn with_claude() -> ProviderResult<Self> {
        let profile = ProviderProfile::claude().map_err(|err| {
            ProviderError::provider(format!("failed to build claude profile: {err}"))
        })?;
        let mut registry = Self::new();
        registry.insert(profile);
        Ok(registry)
    }

    /// Registry with the built-in `cursor` profile (resolves `cursor-agent` at call time).
    ///
    /// # Errors
    /// Returns [`ProviderError`] when the Cursor profile cannot be built.
    pub fn with_cursor() -> ProviderResult<Self> {
        let profile = ProviderProfile::cursor().map_err(|err| {
            ProviderError::provider(format!("failed to build cursor profile: {err}"))
        })?;
        let mut registry = Self::new();
        registry.insert(profile);
        Ok(registry)
    }

    /// Registry with both built-in ACP profiles (`claude` and `cursor`).
    ///
    /// # Errors
    /// Returns [`ProviderError`] when either profile cannot be built.
    pub fn with_builtins() -> ProviderResult<Self> {
        let mut registry = Self::with_claude()?;
        let cursor = ProviderProfile::cursor().map_err(|err| {
            ProviderError::provider(format!("failed to build cursor profile: {err}"))
        })?;
        registry.insert(cursor);
        Ok(registry)
    }

    /// Registry containing only the `fake` profile for `binary`.
    ///
    /// # Errors
    /// Returns [`ProviderError`] when the fake profile cannot be built.
    pub fn with_fake(binary: PathBuf) -> ProviderResult<Self> {
        let profile = ProviderProfile::fake(binary).map_err(|err| {
            ProviderError::provider(format!("failed to build fake profile: {err}"))
        })?;
        let mut registry = Self::new();
        registry.insert(profile);
        Ok(registry)
    }

    /// Inserts or replaces a profile keyed by its provider id.
    pub fn insert(&mut self, profile: ProviderProfile) {
        self.profiles.insert(profile.provider().clone(), profile);
    }

    /// Registered provider ids, sorted lexicographically.
    #[must_use]
    pub fn list_provider_ids(&self) -> Vec<ProviderId> {
        let mut ids: Vec<ProviderId> = self.profiles.keys().cloned().collect();
        ids.sort_by(|left, right| left.as_str().cmp(right.as_str()));
        ids
    }

    /// Looks up a profile.
    ///
    /// # Errors
    /// Returns [`ProviderError::Provider`] when the provider is unknown.
    pub fn get(&self, provider: &ProviderId) -> ProviderResult<&ProviderProfile> {
        self.profiles
            .get(provider)
            .ok_or_else(|| ProviderError::provider(format!("unknown provider `{provider}`")))
    }

    /// Mutable lookup (for test helpers that set a script path).
    pub fn get_mut(&mut self, provider: &ProviderId) -> ProviderResult<&mut ProviderProfile> {
        self.profiles
            .get_mut(provider)
            .ok_or_else(|| ProviderError::provider(format!("unknown provider `{provider}`")))
    }

    /// Lists models for a provider: cached discovery if present, otherwise the profile fallback.
    ///
    /// Data only — no network or process spawn.
    ///
    /// # Errors
    /// Returns [`ProviderError::Provider`] when the provider is unknown.
    pub fn list_models(&self, provider: &ProviderId) -> ProviderResult<ModelCatalog> {
        if let Some(cached) = self.catalog_cache.get(provider) {
            return Ok(cached.clone());
        }
        let profile = self.get(provider)?;
        Ok(ModelCatalog::fallback(
            provider.clone(),
            profile.fallback_models().to_vec(),
        ))
    }

    /// Stores a discovered catalog in the in-memory cache (replaces any previous entry).
    pub fn cache_models(&mut self, catalog: ModelCatalog) {
        self.catalog_cache.insert(catalog);
    }

    /// Parses a recorded `session/new` JSON payload and caches it as discovered models.
    ///
    /// # Errors
    /// Returns [`ProviderError::Provider`] when the provider is unknown or no models parse.
    pub fn discover_models_from_json(
        &mut self,
        provider: &ProviderId,
        value: &Value,
    ) -> ProviderResult<ModelCatalog> {
        let _profile = self.get(provider)?;
        let models = parse_models_from_session_new(value);
        if models.is_empty() {
            return Err(ProviderError::provider(format!(
                "no models found in discovery payload for `{provider}`"
            )));
        }
        let catalog = ModelCatalog::discovered(provider.clone(), models);
        self.catalog_cache.insert(catalog.clone());
        Ok(catalog)
    }

    /// Clears the in-memory catalog cache (profiles unchanged).
    pub fn clear_model_cache(&mut self) {
        self.catalog_cache.clear();
    }

    /// Doctor health for a registered profile (shared by ACP and headless connectors).
    #[must_use]
    pub(crate) async fn check_health(
        &self,
        provider: &ProviderId,
        chosen: Option<&std::path::Path>,
    ) -> ProviderHealth {
        match self.get(provider) {
            Ok(profile) if profile.provider().as_str() == "fake" => ProviderHealth {
                provider: provider.clone(),
                installed: true,
                version: Some("fake".to_owned()),
                logged_in: Some(true),
                problems: Vec::new(),
                fix_hint: None,
            },
            Ok(profile) if profile.provider().as_str() == "claude" => {
                check_claude(provider, profile.binary(), chosen).await
            }
            Ok(profile) if profile.provider().as_str() == "cursor" => {
                check_cursor(provider, profile.binary(), chosen).await
            }
            Ok(_) => ProviderHealth {
                provider: provider.clone(),
                installed: true,
                version: None,
                logged_in: None,
                problems: Vec::new(),
                fix_hint: None,
            },
            Err(_) => ProviderHealth {
                provider: provider.clone(),
                installed: false,
                version: None,
                logged_in: None,
                problems: vec![format!("provider `{provider}` is not registered")],
                fix_hint: Some("register the provider profile or use `fake` in tests".to_owned()),
            },
        }
    }
}

#[cfg(test)]
mod tests;
