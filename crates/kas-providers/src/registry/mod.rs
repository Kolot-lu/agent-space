//! Provider registry: lookup profiles by [`ProviderId`] and list model catalogs.

mod isolation;

use crate::catalog::{ModelCatalog, parse_models_from_session_new};
use crate::error::{ProviderError, ProviderResult};
use crate::process::Spawner;
use crate::profile::ProviderProfile;
use crate::profiles::{AdapterLookup, setup_spec_for};
use kas_app::{ProcessSpawner, ProviderHealth, SingleFlight};
use kas_domain::ProviderId;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::UtcOffset;

/// Table of known provider profiles.
#[derive(Debug, Clone)]
pub struct ProviderRegistry {
    profiles: HashMap<ProviderId, ProviderProfile>,
    /// Host local UTC offset used when parsing clock-of-day limit reset phrases.
    local_offset: UtcOffset,
    /// Starts every provider process (sessions, discovery, health probes).
    spawner: Spawner,
    /// Health checks that are running now; every clone of the registry shares them.
    checks: SingleFlight<ProviderHealth>,
    /// Whether only explicit binaries are used (see [`crate::ProviderClis::Isolated`]).
    isolated: bool,
    /// Finds the adapter KAS downloaded, for health checks.
    adapter: AdapterLookup,
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ProviderRegistry {
    /// Empty registry (local offset defaults to UTC).
    #[must_use]
    pub fn new() -> Self {
        Self {
            profiles: HashMap::new(),
            local_offset: UtcOffset::UTC,
            spawner: Spawner::default(),
            checks: SingleFlight::default(),
            isolated: false,
            adapter: AdapterLookup::default(),
        }
    }

    /// Uses `spawner` for every provider process (sessions, discovery, health probes).
    ///
    /// Until set, every spawn fails with "process spawner not configured".
    #[must_use]
    pub fn with_spawner(mut self, spawner: Arc<dyn ProcessSpawner>) -> Self {
        self.spawner = Spawner::new(spawner);
        self
    }

    /// The configured process spawner.
    #[must_use]
    pub fn spawner(&self) -> Arc<dyn ProcessSpawner> {
        self.spawner.shared()
    }

    /// Where KAS keeps its own downloads, so a check can see the adapter there.
    #[must_use]
    pub fn with_providers_root(mut self, providers_root: PathBuf) -> Self {
        self.adapter = self.adapter.in_root(providers_root);
        self
    }

    /// Sets the host local UTC offset for limit-reset clock parsing.
    #[must_use]
    pub fn with_local_offset(mut self, offset: UtcOffset) -> Self {
        self.local_offset = offset;
        self
    }

    /// Host local UTC offset carried for provider limit classification.
    #[must_use]
    pub fn local_offset(&self) -> UtcOffset {
        self.local_offset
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

    /// Registry with built-in ACP profiles (`claude`, `cursor`, `opencode`).
    ///
    /// # Errors
    /// Returns [`ProviderError`] when a profile cannot be built.
    pub fn with_builtins() -> ProviderResult<Self> {
        let mut registry = Self::with_claude()?;
        let cursor = ProviderProfile::cursor().map_err(|err| {
            ProviderError::provider(format!("failed to build cursor profile: {err}"))
        })?;
        registry.insert(cursor);
        let opencode = ProviderProfile::opencode().map_err(|err| {
            ProviderError::provider(format!("failed to build opencode profile: {err}"))
        })?;
        registry.insert(opencode);
        Ok(registry)
    }

    /// Registry with the built-in `opencode` profile.
    ///
    /// # Errors
    /// Returns [`ProviderError`] when the `opencode` profile cannot be built.
    pub fn with_opencode() -> ProviderResult<Self> {
        let profile = ProviderProfile::opencode().map_err(|err| {
            ProviderError::provider(format!("failed to build opencode profile: {err}"))
        })?;
        let mut registry = Self::new();
        registry.insert(profile);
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

    /// Lists models for a provider from the profile fallback (static catalog).
    ///
    /// Data only — no network or process spawn. Live discovery is
    /// [`crate::AcpModelDiscovery`].
    ///
    /// # Errors
    /// Returns [`ProviderError::Provider`] when the provider is unknown.
    pub fn list_models(&self, provider: &ProviderId) -> ProviderResult<ModelCatalog> {
        let profile = self.get(provider)?;
        Ok(ModelCatalog::fallback(
            provider.clone(),
            profile.fallback_models().to_vec(),
        ))
    }

    /// Parses a recorded `session/new` JSON payload into a discovered catalog (tests/fixtures).
    ///
    /// # Errors
    /// Returns [`ProviderError::Provider`] when the provider is unknown or no models parse.
    pub fn discover_models_from_json(
        &self,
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
        Ok(ModelCatalog::discovered(provider.clone(), models))
    }

    /// Doctor health for a registered profile (shared by ACP and headless connectors).
    #[must_use]
    pub(crate) async fn check_health(
        &self,
        provider: &ProviderId,
        chosen: Option<&Path>,
    ) -> ProviderHealth {
        // A check starts the provider CLI: concurrent callers share the running one.
        let key = format!("{provider}|{}", chosen.unwrap_or(Path::new("")).display());
        let registry = self.clone();
        let id = provider.clone();
        let binary = chosen.map(Path::to_path_buf);
        let shared = self
            .checks
            .run(key, || async move {
                registry.run_health_check(&id, binary.as_deref()).await
            })
            .await;
        shared.unwrap_or_else(|| ProviderHealth {
            provider: provider.clone(),
            // Not known to be absent: a check that broke is a failure.
            installed: true,
            version: None,
            logged_in: None,
            problems: vec![format!("the check of provider `{provider}` stopped")],
            fix_hint: None,
        })
    }

    async fn run_health_check(
        &self,
        provider: &ProviderId,
        chosen: Option<&Path>,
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
            Ok(profile) if self.isolated => self.isolated_health(profile, chosen).await,
            Ok(profile) => {
                let check = profile
                    .setup()
                    .and_then(|setup| setup.health_check)
                    .or_else(|| {
                        setup_spec_for(profile.provider().as_str())
                            .and_then(|spec| spec.health_check)
                    });
                let binary = setup_spec_for(profile.provider().as_str())
                    .filter(|setup| setup.kas_adapter)
                    .and_then(|_| self.adapter.kas_copy())
                    .unwrap_or_else(|| profile.binary().clone());
                match check {
                    Some(check) => {
                        check(
                            provider.clone(),
                            binary,
                            chosen.map(Path::to_path_buf),
                            self.spawner(),
                        )
                        .await
                    }
                    None => ProviderHealth {
                        provider: provider.clone(),
                        installed: true,
                        version: None,
                        logged_in: None,
                        problems: Vec::new(),
                        fix_hint: None,
                    },
                }
            }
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
