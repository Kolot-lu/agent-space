//! Headless `-p` + NDJSON fallback connector for CLIs without ACP.
//!
//! Used when a [`crate::ProviderProfile`] prefers headless or marks ACP unavailable.
//! One CLI process is spawned per prompt; stdout is parsed as stream-json NDJSON.

mod parse;
mod session;

pub use parse::{extract_session_id, parse_headless_fixture, parse_headless_ndjson};

use crate::connector_catalog::{model_options, provider_infos};
use crate::error::{ProviderError, ProviderResult};
use crate::profile::ProviderProfile;
use crate::registry::ProviderRegistry;
use kas_app::{
    AgentConnector, AgentSession, AppError, AppResult, EventSink, LaunchSpec, ModelOption,
    ProviderHealth, ProviderInfo,
};
use kas_domain::ProviderId;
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
        self.start_inner(spec, sink).map_err(AppError::from)
    }

    async fn check(&self, provider: &ProviderId) -> ProviderHealth {
        self.registry.check_health(provider).await
    }

    fn supports_mcp(&self, provider: &ProviderId) -> bool {
        self.registry
            .get(provider)
            .is_ok_and(ProviderProfile::supports_mcp)
    }

    fn providers(&self) -> Vec<ProviderInfo> {
        provider_infos(&self.registry)
    }

    fn models(&self, provider: &ProviderId) -> AppResult<Vec<ModelOption>> {
        model_options(&self.registry, provider)
    }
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
        let initial = match &spec.resume_session {
            Some(id) => id.clone(),
            None => pending_session_id()?,
        };
        Ok(Arc::new(HeadlessSession::new(
            profile, spec.cwd, sink, initial,
        )))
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

    async fn check(&self, provider: &ProviderId) -> ProviderHealth {
        HeadlessConnector::new(self.registry.clone())
            .check(provider)
            .await
    }

    fn supports_mcp(&self, provider: &ProviderId) -> bool {
        self.registry
            .get(provider)
            .is_ok_and(ProviderProfile::supports_mcp)
    }

    fn providers(&self) -> Vec<ProviderInfo> {
        provider_infos(&self.registry)
    }

    fn models(&self, provider: &ProviderId) -> AppResult<Vec<ModelOption>> {
        model_options(&self.registry, provider)
    }
}
