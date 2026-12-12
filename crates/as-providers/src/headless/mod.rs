//! Headless `-p` + NDJSON fallback connector (D12).
//!
//! Used when a [`crate::ProviderProfile`] prefers headless or marks ACP unavailable.
//! One CLI process is spawned per prompt; stdout is parsed as stream-json NDJSON.

mod parse;
mod session;

pub use parse::{extract_session_id, parse_headless_fixture, parse_headless_ndjson};

use crate::error::{ProviderError, ProviderResult, into_app_result};
use crate::profiles::{check_claude, check_cursor};
use crate::registry::ProviderRegistry;
use as_app::{
    AgentConnector, AgentSession, AppError, AppResult, EventSink, LaunchSpec, ProviderHealth,
};
use as_domain::ProviderId;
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
        into_app_result(self.start_inner(spec, sink))
    }

    async fn check(&self, provider: &ProviderId) -> ProviderHealth {
        match self.registry.get(provider) {
            Ok(profile) if profile.provider().as_str() == "fake" => ProviderHealth {
                provider: provider.clone(),
                installed: true,
                version: Some("fake".to_owned()),
                logged_in: Some(true),
                problems: Vec::new(),
                fix_hint: None,
            },
            Ok(profile) if profile.provider().as_str() == "claude" => {
                check_claude(provider, profile.binary()).await
            }
            Ok(profile) if profile.provider().as_str() == "cursor" => {
                check_cursor(provider, profile.binary()).await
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
}
