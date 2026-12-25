//! Headless `-p` + NDJSON fallback connector for CLIs without ACP.
//!
//! Used when a [`crate::ProviderProfile`] prefers headless or marks ACP unavailable.
//! One CLI process is spawned per prompt; stdout is parsed as stream-json NDJSON.

mod parse;
mod session;

pub use parse::{
    extract_session_id, parse_headless_fixture, parse_headless_ndjson, parse_headless_ndjson_at,
};

use crate::error::{ProviderError, ProviderResult};
use crate::registry::ProviderRegistry;
use kas_app::{AgentConnector, AgentSession, AppError, AppResult, EventSink, LaunchSpec};
use session::{HeadlessSession, pending_session_id};
use std::sync::Arc;

/// Headless-backed [`AgentConnector`].
///
/// Construct with [`HeadlessConnector::new`]. Profiles must carry headless argv via
/// [`crate::ProviderProfile::with_headless`].
pub struct HeadlessConnector {
    registry: ProviderRegistry,
}

impl HeadlessConnector {
    /// Creates a connector that resolves providers through `registry`.
    #[must_use]
    pub fn new(registry: ProviderRegistry) -> Self {
        Self { registry }
    }
}

#[async_trait::async_trait]
impl AgentConnector for HeadlessConnector {
    async fn start(
        &self,
        spec: LaunchSpec,
        sink: Arc<dyn EventSink>,
    ) -> AppResult<Arc<dyn AgentSession>> {
        crate::connector_catalog::reject_if_planned(&spec.model.provider)?;
        self.start_inner(spec, sink).map_err(AppError::from)
    }

    fn supports_resume(&self, provider: &kas_domain::ProviderId) -> bool {
        self.registry.get(provider).is_ok()
    }

    async fn check(&self, provider: &kas_domain::ProviderId) -> kas_app::ProviderHealth {
        if let Some(health) = crate::connector_catalog::planned_check(provider) {
            return health;
        }
        self.registry.check_health(provider, None).await
    }

    crate::connector_catalog::impl_registry_connector_catalog!();
}

impl HeadlessConnector {
    fn start_inner(
        &self,
        spec: LaunchSpec,
        sink: Arc<dyn EventSink>,
    ) -> ProviderResult<Arc<dyn AgentSession>> {
        let profile = self.registry.get(&spec.model.provider)?.clone();
        if profile.headless_args().is_empty() {
            return Err(ProviderError::provider(format!(
                "provider `{}` has no headless args configured",
                profile.provider()
            )));
        }
        let settings_args =
            crate::acp::env_guard::claude_settings(profile.capabilities().env_deny(), &spec)
                .map_or_else(Vec::new, |settings| {
                    vec!["--settings".to_owned(), settings.to_string()]
                });
        let initial = match &spec.resume_session {
            Some(id) => id.clone(),
            None => pending_session_id()?,
        };
        Ok(Arc::new(
            HeadlessSession::new(
                profile,
                spec.cwd,
                sink,
                initial,
                spec.extra_env,
                spec.binary_override,
                &self.registry,
            )
            .with_args(settings_args),
        ))
    }
}

/// Picks ACP vs headless based on profile data; thin routing facade for callers.
pub struct RoutingConnector {
    registry: ProviderRegistry,
}

impl RoutingConnector {
    /// Creates a router over the given registry.
    #[must_use]
    pub fn new(registry: ProviderRegistry) -> Self {
        Self { registry }
    }
}

#[async_trait::async_trait]
impl AgentConnector for RoutingConnector {
    async fn start(
        &self,
        spec: LaunchSpec,
        sink: Arc<dyn EventSink>,
    ) -> AppResult<Arc<dyn AgentSession>> {
        crate::connector_catalog::reject_if_planned(&spec.model.provider)?;
        let profile = self
            .registry
            .get(&spec.model.provider)
            .map_err(AppError::from)?;
        if profile.uses_headless() {
            HeadlessConnector::new(self.registry.clone())
                .start(spec, sink)
                .await
        } else {
            crate::AcpConnector::new(self.registry.clone())
                .start(spec, sink)
                .await
        }
    }

    fn supports_resume(&self, provider: &kas_domain::ProviderId) -> bool {
        match self.registry.get(provider) {
            Ok(profile) if profile.uses_headless() => true,
            Ok(profile) => profile.supports_load(),
            Err(_) => false,
        }
    }

    async fn check(&self, provider: &kas_domain::ProviderId) -> kas_app::ProviderHealth {
        HeadlessConnector::new(self.registry.clone())
            .check(provider)
            .await
    }

    crate::connector_catalog::impl_registry_connector_catalog!();
}
