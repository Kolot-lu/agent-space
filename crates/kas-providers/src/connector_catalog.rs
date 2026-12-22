//! Shared [`AgentConnector`] catalog helpers over [`ProviderRegistry`].

use crate::known::{self, FAKE_PROVIDER, KNOWN_PROVIDERS};
use crate::profile::ProviderProfile;
use crate::registry::ProviderRegistry;
use kas_app::{
    AppError, AppResult, ModelOption, ProviderAvailability, ProviderHealth, ProviderInfo,
    provider_not_supported_yet,
};
use kas_domain::ProviderId;

/// Shared `supports_mcp` / `providers` / `models` for registry-backed connectors.
macro_rules! impl_registry_connector_catalog {
    () => {
        fn supports_mcp(&self, provider: &::kas_domain::ProviderId) -> bool {
            $crate::connector_catalog::supports_mcp(&self.registry, provider)
        }

        fn compaction_signal(&self, provider: &::kas_domain::ProviderId) -> bool {
            $crate::connector_catalog::compaction_signal(&self.registry, provider)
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

/// Whether the registered profile signals finished context compactions.
#[must_use]
pub(crate) fn compaction_signal(registry: &ProviderRegistry, provider: &ProviderId) -> bool {
    registry
        .get(provider)
        .is_ok_and(|profile| profile.capabilities().compaction_signal())
}

/// Rejects a planned catalog provider before spawn.
///
/// # Errors
/// [`AppError::Validation`] when `provider` is listed as coming soon.
pub(crate) fn reject_if_planned(provider: &ProviderId) -> AppResult<()> {
    if known::is_planned(provider) {
        Err(provider_not_supported_yet(provider))
    } else {
        Ok(())
    }
}

/// Health for a planned provider, if `provider` is in the catalog as coming soon.
#[must_use]
pub(crate) fn planned_check(provider: &ProviderId) -> Option<ProviderHealth> {
    known::is_planned(provider).then(|| known::planned_health(provider))
}

/// Known catalog in display order; `fake` is last when registered.
#[must_use]
pub(crate) fn provider_infos(registry: &ProviderRegistry) -> Vec<ProviderInfo> {
    let mut infos: Vec<ProviderInfo> = KNOWN_PROVIDERS
        .iter()
        .filter_map(|known| {
            let (supports_mcp, skills_dir, env_deny) = match known.availability {
                ProviderAvailability::Planned => (false, None, None),
                ProviderAvailability::Available => {
                    let id = ProviderId::new(known.id).ok()?;
                    match registry.get(&id) {
                        Ok(profile) => (
                            profile.supports_mcp(),
                            profile.skills_dir().map(str::to_owned),
                            profile.capabilities().env_deny(),
                        ),
                        Err(_) => (false, None, None),
                    }
                }
            };
            known::info(known, supports_mcp, skills_dir, env_deny)
        })
        .collect();
    if let Some(fake) = fake_info(registry) {
        infos.push(fake);
    }
    infos
}

fn fake_info(registry: &ProviderRegistry) -> Option<ProviderInfo> {
    let id = ProviderId::new(FAKE_PROVIDER.id).ok()?;
    let profile = registry.get(&id).ok()?;
    known::info(
        &FAKE_PROVIDER,
        profile.supports_mcp(),
        profile.skills_dir().map(str::to_owned),
        profile.capabilities().env_deny(),
    )
}

/// Maps a registry model catalog onto port [`ModelOption`]s.
///
/// # Errors
/// [`AppError::NotFound`] when `provider` is not registered.
pub(crate) fn model_options(
    registry: &ProviderRegistry,
    provider: &ProviderId,
) -> AppResult<Vec<ModelOption>> {
    if known::is_planned(provider) {
        return Ok(Vec::new());
    }
    let catalog = registry
        .list_models(provider)
        .map_err(|_| AppError::NotFound {
            entity: "provider",
            id: provider.as_str().to_owned(),
        })?;
    Ok(catalog
        .models()
        .iter()
        .map(crate::catalog::ModelCatalogEntry::to_app_option)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AcpConnector;
    use kas_app::{AgentConnector, LaunchSpec};
    use kas_domain::{AgentId, ModelChoice, ModelId, PermissionMode};
    use std::path::PathBuf;
    use std::sync::Arc;
    use uuid::Uuid;

    fn connector_with_builtins_and_fake() -> AcpConnector {
        let mut registry = ProviderRegistry::with_builtins().expect("builtins");
        let fake = crate::ProviderProfile::fake(PathBuf::from("fake-acp-agent")).expect("fake");
        registry.insert(fake);
        AcpConnector::new(registry)
    }

    #[test]
    fn providers_lists_known_catalog_with_fake_last() {
        let connector = connector_with_builtins_and_fake();
        let providers = connector.providers();
        assert_eq!(providers.len(), KNOWN_PROVIDERS.len() + 1);
        for (info, known) in providers.iter().zip(KNOWN_PROVIDERS.iter()) {
            assert_eq!(info.id.as_str(), known.id);
            assert_eq!(info.display_name, known.display_name);
            assert_eq!(info.availability, known.availability);
            let expect_mcp = matches!(known.availability, ProviderAvailability::Available);
            assert_eq!(info.supports_mcp, expect_mcp);
        }
        let fake = providers.last().expect("fake");
        assert_eq!(fake.id.as_str(), FAKE_PROVIDER.id);
        assert_eq!(fake.display_name, FAKE_PROVIDER.display_name);
        assert_eq!(fake.availability, FAKE_PROVIDER.availability);
        assert!(fake.supports_mcp);
        assert_eq!(fake.skills_dir, None);
        assert_eq!(fake.env_deny, None);
        let claude = providers
            .iter()
            .find(|info| info.id.as_str() == "claude")
            .expect("claude");
        assert_eq!(claude.skills_dir.as_deref(), Some(".claude/skills"));
        assert_eq!(claude.env_deny, Some(kas_app::EnvDenyStyle::ClaudeSettings));
        let cursor = providers
            .iter()
            .find(|info| info.id.as_str() == "cursor")
            .expect("cursor");
        assert_eq!(cursor.skills_dir, None);
        assert_eq!(cursor.env_deny, Some(kas_app::EnvDenyStyle::CursorIgnore));
        let opencode = providers
            .iter()
            .find(|info| info.id.as_str() == "opencode")
            .expect("opencode");
        assert_eq!(opencode.skills_dir, None);
        assert_eq!(opencode.env_deny, None);
        assert!(opencode.supports_mcp);
    }

    #[test]
    fn providers_omit_fake_when_unregistered() {
        let registry = ProviderRegistry::with_builtins().expect("builtins");
        let infos = provider_infos(&registry);
        let ids: Vec<&str> = infos.iter().map(|p| p.id.as_str()).collect();
        assert!(!ids.contains(&"fake"));
        assert_eq!(ids.last().copied(), Some("copilot"));
    }

    #[test]
    fn models_returns_profile_fallback() {
        let connector = connector_with_builtins_and_fake();
        let provider = ProviderId::new("claude").expect("id");
        let fallback = connector.models(&provider).expect("fallback");
        assert!(fallback.len() > 1);
        assert!(fallback.iter().any(|m| m.id.as_str() == "opus"));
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

    #[test]
    fn models_planned_provider_is_empty() {
        let connector = connector_with_builtins_and_fake();
        let planned = ProviderId::new("codex").expect("id");
        let models = connector.models(&planned).expect("planned");
        assert_eq!(models, []);
    }

    #[tokio::test]
    async fn check_planned_provider_reports_unsupported() {
        let connector = connector_with_builtins_and_fake();
        let planned = ProviderId::new("codex").expect("id");
        let health = connector.check(&planned).await;
        assert!(!health.installed);
        assert!(
            health
                .problems
                .iter()
                .any(|problem| problem.contains("not supported yet"))
        );
    }

    #[tokio::test]
    async fn start_planned_provider_is_rejected() {
        let connector = connector_with_builtins_and_fake();
        let spec = LaunchSpec {
            agent_id: AgentId::from_uuid(Uuid::from_u128(1)),
            model: ModelChoice {
                provider: ProviderId::new("codex").expect("id"),
                model: ModelId::new("gpt-5").expect("model"),
                reasoning_effort: None,
            },
            permission_mode: PermissionMode::Manual,
            cwd: PathBuf::from("."),
            resume_session: None,
            mcp: None,
            binary_override: None,
            extra_env: kas_app::ProcessEnv::new(),
            extra_mcp: Vec::new(),
            extra_dirs: Vec::new(),
        };
        let Err(err) = connector.start(spec, Arc::new(NoopSink)).await else {
            panic!("planned provider must not start");
        };
        assert!(
            matches!(err, AppError::Validation(msg) if msg.contains("Provider `codex` is not supported yet"))
        );
    }

    struct NoopSink;

    #[async_trait::async_trait]
    impl kas_app::EventSink for NoopSink {
        async fn emit(&self, _kind: kas_domain::AgentEventKind) {}

        async fn request_permission(
            &self,
            _id: kas_domain::PermissionRequestId,
            _prompt: kas_app::PermissionPrompt,
        ) -> kas_app::AppResult<()> {
            Ok(())
        }
    }
}
