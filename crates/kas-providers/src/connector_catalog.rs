//! Shared [`AgentConnector`] catalog helpers over [`ProviderRegistry`].

use crate::profile::ProviderProfile;
use crate::registry::ProviderRegistry;
use kas_app::{AppError, AppResult, ModelOption, ProviderInfo};
use kas_domain::ProviderId;

/// Shared `supports_mcp` / `providers` / `models` for registry-backed connectors.
macro_rules! impl_registry_connector_catalog {
    () => {
        fn supports_mcp(&self, provider: &::kas_domain::ProviderId) -> bool {
            $crate::connector_catalog::supports_mcp(&self.registry, provider)
        }

        fn providers(&self) -> Vec<::kas_app::ProviderInfo> {
            $crate::connector_catalog::provider_infos(&self.registry)
        }

        fn models(
            &self,
            provider: &::kas_domain::ProviderId,
        ) -> ::kas_app::AppResult<Vec<::kas_app::ModelOption>> {
            $crate::connector_catalog::model_options(&self.registry, provider)
        }
    };
}
pub(crate) use impl_registry_connector_catalog;

/// Whether the registered profile advertises MCP support.
#[must_use]
pub(crate) fn supports_mcp(registry: &ProviderRegistry, provider: &ProviderId) -> bool {
    registry
        .get(provider)
        .is_ok_and(ProviderProfile::supports_mcp)
}

/// Registered providers from `registry`, sorted by id.
#[must_use]
pub(crate) fn provider_infos(registry: &ProviderRegistry) -> Vec<ProviderInfo> {
    registry
        .list_provider_ids()
        .into_iter()
        .filter_map(|id| {
            let profile = registry.get(&id).ok()?;
            Some(ProviderInfo {
                id,
                supports_mcp: profile.supports_mcp(),
            })
        })
        .collect()
}

/// Maps a registry model catalog onto port [`ModelOption`]s.
///
/// # Errors
/// [`AppError::NotFound`] when `provider` is not registered.
pub(crate) fn model_options(
    registry: &ProviderRegistry,
    provider: &ProviderId,
) -> AppResult<Vec<ModelOption>> {
    let catalog = registry
        .list_models(provider)
        .map_err(|_| AppError::NotFound {
            entity: "provider",
            id: provider.as_str().to_owned(),
        })?;
    Ok(catalog
        .models()
        .iter()
        .map(|entry| ModelOption {
            id: entry.id().clone(),
            reasoning_efforts: entry.reasoning_efforts().to_vec(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AcpConnector;
    use crate::catalog::{ModelCatalog, ModelCatalogEntry};
    use kas_app::AgentConnector;
    use kas_domain::ModelId;
    use std::path::PathBuf;

    fn connector_with_builtins_and_fake() -> AcpConnector {
        let mut registry = ProviderRegistry::with_builtins().expect("builtins");
        let fake = crate::ProviderProfile::fake(PathBuf::from("fake-acp-agent")).expect("fake");
        registry.insert(fake);
        AcpConnector::new(registry)
    }

    #[test]
    fn providers_lists_claude_cursor_fake_sorted_with_mcp() {
        let connector = connector_with_builtins_and_fake();
        let providers = connector.providers();
        let ids: Vec<&str> = providers.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["claude", "cursor", "fake"]);
        assert!(providers.iter().all(|p| p.supports_mcp));
    }

    #[test]
    fn models_returns_fallback_then_discovered() {
        let mut connector = connector_with_builtins_and_fake();
        let provider = ProviderId::new("claude").expect("id");
        let fallback = connector.models(&provider).expect("fallback");
        assert!(fallback.len() > 1);
        assert!(fallback.iter().any(|m| m.id.as_str() == "opus"));
        connector.cache_models(ModelCatalog::discovered(
            provider.clone(),
            vec![ModelCatalogEntry::new(
                ModelId::new("haiku-only").expect("model"),
            )],
        ));
        let discovered = connector.models(&provider).expect("discovered");
        assert_eq!(discovered.len(), 1);
        assert_eq!(discovered[0].id.as_str(), "haiku-only");
    }

    #[test]
    fn models_unknown_provider_is_not_found() {
        let connector = connector_with_builtins_and_fake();
        let missing = ProviderId::new("missing").expect("id");
        let err = connector.models(&missing).expect_err("missing");
        assert!(matches!(
            err,
            AppError::NotFound {
                entity: "provider",
                ..
            }
        ));
    }
}
