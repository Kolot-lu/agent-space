//! Provider registry: lookup profiles by [`ProviderId`].

use crate::error::{ProviderError, ProviderResult};
use crate::profile::ProviderProfile;
use as_domain::ProviderId;
use std::collections::HashMap;
use std::path::PathBuf;

/// Table of known provider profiles.
#[derive(Debug, Clone, Default)]
pub struct ProviderRegistry {
    profiles: HashMap<ProviderId, ProviderProfile>,
}

impl ProviderRegistry {
    /// Empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            profiles: HashMap::new(),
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_claude_provider_id() {
        let registry = ProviderRegistry::with_claude().expect("claude registry");
        let id = ProviderId::new("claude").expect("id");
        let profile = registry.get(&id).expect("profile");
        assert_eq!(profile.provider().as_str(), "claude");
    }
}
