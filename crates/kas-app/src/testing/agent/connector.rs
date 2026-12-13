//! Connector that creates [`super::FakeSession`]s and keeps handles for tests.

use super::session::{FakeSession, FakeSessionRecord};
use crate::ports::{
    AgentConnector, AgentSession, EventSink, LaunchSpec, ModelOption, ProviderHealth, ProviderInfo,
};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{AgentId, ModelId, ProviderId, ReasoningEffort, SessionId};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Connector that creates [`FakeSession`]s and keeps handles for tests.
#[derive(Default)]
pub struct FakeConnector {
    next_session: AtomicU64,
    sessions: Mutex<HashMap<AgentId, Arc<FakeSession>>>,
    /// Providers `supports_mcp` should deny (all others answer `true`); see [`Self::deny_mcp`].
    no_mcp: Mutex<HashSet<ProviderId>>,
    /// Registered providers and whether they support MCP (overrides [`Self::deny_mcp`] when set).
    providers: Mutex<BTreeMap<ProviderId, bool>>,
    /// Model catalogs keyed by provider.
    catalogs: Mutex<HashMap<ProviderId, Vec<ModelOption>>>,
}

impl FakeConnector {
    /// Creates an empty connector; every provider supports MCP by default.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes `supports_mcp(provider)` answer `false` for this provider id (tests that need a
    /// coordinator-ineligible provider).
    pub fn deny_mcp(&self, provider: ProviderId) {
        {
            let mut providers = lock(&self.providers);
            if let Some(supports) = providers.get_mut(&provider) {
                *supports = false;
            }
        }
        lock(&self.no_mcp).insert(provider);
    }

    /// Registers a provider for [`AgentConnector::providers`] / [`AgentConnector::models`].
    pub fn register_provider(&self, id: ProviderId, supports_mcp: bool) {
        if !supports_mcp {
            lock(&self.no_mcp).insert(id.clone());
        }
        lock(&self.providers).insert(id, supports_mcp);
    }

    /// Sets the model catalog for a registered provider (creates the provider with MCP if missing).
    pub fn set_models(&self, provider: ProviderId, models: Vec<ModelOption>) {
        let supports_mcp = !lock(&self.no_mcp).contains(&provider);
        lock(&self.providers)
            .entry(provider.clone())
            .or_insert(supports_mcp);
        lock(&self.catalogs).insert(provider, models);
    }

    /// Registers `provider`/`model` (and optional efforts) so settings validation can accept it.
    pub fn allow_model(
        &self,
        provider: &str,
        model: &str,
        efforts: &[&str],
        supports_mcp: bool,
    ) -> AppResult<()> {
        let provider_id = ProviderId::new(provider).map_err(AppError::Domain)?;
        let model_id = ModelId::new(model).map_err(AppError::Domain)?;
        let mut reasoning_efforts = Vec::with_capacity(efforts.len());
        for effort in efforts {
            reasoning_efforts.push(ReasoningEffort::new(*effort).map_err(AppError::Domain)?);
        }
        self.register_provider(provider_id.clone(), supports_mcp);
        let mut catalogs = lock(&self.catalogs);
        let entry = catalogs.entry(provider_id).or_default();
        if let Some(existing) = entry.iter_mut().find(|option| option.id == model_id) {
            existing.reasoning_efforts = reasoning_efforts;
        } else {
            entry.push(ModelOption {
                id: model_id,
                reasoning_efforts,
            });
        }
        Ok(())
    }

    /// Live fake session for `agent`, if `start` was called for it.
    #[must_use]
    pub fn session(&self, agent: AgentId) -> Option<Arc<FakeSession>> {
        lock(&self.sessions).get(&agent).cloned()
    }
}

#[async_trait::async_trait]
impl AgentConnector for FakeConnector {
    async fn start(
        &self,
        spec: LaunchSpec,
        sink: Arc<dyn EventSink>,
    ) -> AppResult<Arc<dyn AgentSession>> {
        let n = self.next_session.fetch_add(1, Ordering::SeqCst) + 1;
        let id = SessionId::new(format!("fake-session-{n}"))
            .map_err(|err| AppError::Provider(err.to_string()))?;
        let session = Arc::new(FakeSession {
            id,
            sink,
            record: Mutex::new(FakeSessionRecord::default()),
            fail_next_prompt: Mutex::new(false),
            fail_next_set_permission_mode: Mutex::new(false),
        });
        lock(&self.sessions).insert(spec.agent_id, Arc::clone(&session));
        Ok(session as Arc<dyn AgentSession>)
    }

    async fn check(&self, provider: &ProviderId) -> ProviderHealth {
        ProviderHealth {
            provider: provider.clone(),
            installed: true,
            version: Some("fake".into()),
            logged_in: Some(true),
            problems: Vec::new(),
            fix_hint: None,
        }
    }

    fn supports_mcp(&self, provider: &ProviderId) -> bool {
        if let Some(supports) = lock(&self.providers).get(provider) {
            return *supports;
        }
        !lock(&self.no_mcp).contains(provider)
    }

    fn providers(&self) -> Vec<ProviderInfo> {
        lock(&self.providers)
            .iter()
            .map(|(id, supports_mcp)| ProviderInfo {
                id: id.clone(),
                supports_mcp: *supports_mcp,
            })
            .collect()
    }

    fn models(&self, provider: &ProviderId) -> AppResult<Vec<ModelOption>> {
        if !lock(&self.providers).contains_key(provider) {
            return Err(AppError::NotFound {
                entity: "provider",
                id: provider.as_str().to_owned(),
            });
        }
        Ok(lock(&self.catalogs)
            .get(provider)
            .cloned()
            .unwrap_or_default())
    }
}
