//! A registry that uses no installed CLI, for runs that must not touch the machine's own.

use super::ProviderRegistry;
use crate::cli::{Caller, ProviderClis};
use crate::profile::ProviderProfile;
use crate::profiles::{installed_health, missing_binary_health, probe_version};
use kas_app::ProviderHealth;
use std::path::Path;

impl ProviderRegistry {
    /// Restricts the built-in profiles to `clis`. The fake provider keeps its own binary.
    #[must_use]
    pub fn with_clis(mut self, clis: &ProviderClis) -> Self {
        let ProviderClis::Isolated(dir) = clis else {
            return self;
        };
        for (provider, profile) in &mut self.profiles {
            if provider.as_str() != "fake" {
                profile.look_only_in(dir);
            }
        }
        self.isolated = true;
        self
    }

    /// Health of the chosen or profile binary alone: nothing is searched for, and only the
    /// version is asked.
    pub(super) async fn isolated_health(
        &self,
        profile: &ProviderProfile,
        chosen: Option<&Path>,
    ) -> ProviderHealth {
        let provider = profile.provider().clone();
        let binary = chosen.unwrap_or_else(|| profile.binary());
        if !binary.is_file() {
            return missing_binary_health(
                provider,
                format!("`{}` not found", binary.display()),
                "install the provider CLI".to_owned(),
            );
        }
        let spawner = self.spawner();
        let version = probe_version(spawner.as_ref(), binary, &provider, Caller::Health).await;
        installed_health(provider, version, None, Vec::new(), None)
    }
}
