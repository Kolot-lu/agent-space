//! Connector that creates [`super::FakeSession`]s and keeps handles for tests.

use super::session::{FakeSession, FakeSessionRecord};
use crate::ports::{
    AgentConnector, AgentSession, EnvDenyStyle, EventSink, LaunchSpec, ModelOption,
    ProviderAvailability, ProviderHealth, ProviderInfo,
};
use crate::testing::util::lock;
use crate::{AppError, AppResult, provider_not_supported_yet};
use kas_domain::{AccountUsage, AgentId, ModelId, ProviderId, ReasoningEffort, SessionId};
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
    /// Providers whose compaction signal is reliable; see [`Self::set_compaction_signal`].
    compaction: Mutex<HashSet<ProviderId>>,
    /// Registered providers (overrides [`Self::deny_mcp`] when set).
    providers: Mutex<BTreeMap<ProviderId, ProviderInfo>>,
    /// Model catalogs keyed by provider.
    catalogs: Mutex<HashMap<ProviderId, Vec<ModelOption>>>,
    /// Launch specs passed to [`AgentConnector::start`], oldest first.
    launches: Mutex<Vec<LaunchSpec>>,
    /// Snapshot published to the sink after a successful [`AgentConnector::start`].
    usage_on_start: Mutex<Option<AccountUsage>>,
    pub(super) resume: super::resume::ResumeKnobs,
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
            if let Some(info) = providers.get_mut(&provider) {
                info.supports_mcp = false;
            }
        }
        lock(&self.no_mcp).insert(provider);
    }

    /// Makes `compaction_signal(provider)` answer `signal` (default `false`).
    pub fn set_compaction_signal(&self, provider: ProviderId, signal: bool) {
        let mut set = lock(&self.compaction);
        if signal {
            set.insert(provider);
        } else {
            set.remove(&provider);
        }
    }

    /// Registers a provider for [`AgentConnector::providers`] / [`AgentConnector::models`].
    pub fn register_provider(&self, id: ProviderId, supports_mcp: bool) {
        if !supports_mcp {
            lock(&self.no_mcp).insert(id.clone());
        }
        let mut providers = lock(&self.providers);
        match providers.get_mut(&id) {
            Some(info) => info.supports_mcp = supports_mcp,
            None => {
                providers.insert(id.clone(), listed_provider(id, supports_mcp));
            }
        }
    }

    /// Registers a full catalog row (display name and availability).
    pub fn register_info(&self, info: ProviderInfo) {
        if !info.supports_mcp {
            lock(&self.no_mcp).insert(info.id.clone());
        }
        lock(&self.providers).insert(info.id.clone(), info);
    }

    /// Registers a planned (coming soon) provider for catalog and rejection tests.
    ///
    /// # Errors
    /// [`AppError::Domain`] when `id` is not a valid provider id.
    pub fn register_planned(&self, id: &str, display_name: &str) -> AppResult<()> {
        let provider_id = ProviderId::new(id).map_err(AppError::Domain)?;
        self.register_info(ProviderInfo {
            id: provider_id,
            display_name: display_name.to_owned(),
            supports_mcp: false,
            availability: ProviderAvailability::Planned,
            skills_dir: None,
            env_deny: None,
        });
        Ok(())
    }

    /// Sets the native skills folder for a registered provider.
    pub fn with_skills_dir(&self, provider: ProviderId, dir: Option<String>) {
        self.update_info(provider, |info| info.skills_dir = dir);
    }

    /// Sets the `.env*` deny style for a registered provider.
    pub fn with_env_deny(&self, provider: ProviderId, style: Option<EnvDenyStyle>) {
        self.update_info(provider, |info| info.env_deny = style);
    }

    fn update_info(&self, provider: ProviderId, update: impl FnOnce(&mut ProviderInfo)) {
        let supports_mcp = !lock(&self.no_mcp).contains(&provider);
        let mut providers = lock(&self.providers);
        let info = providers
            .entry(provider.clone())
            .or_insert_with(|| listed_provider(provider, supports_mcp));
        update(info);
    }

    /// Sets the model catalog for a registered provider (creates the provider with MCP if missing).
    pub fn set_models(&self, provider: ProviderId, models: Vec<ModelOption>) {
        let supports_mcp = !lock(&self.no_mcp).contains(&provider);
        lock(&self.providers)
            .entry(provider.clone())
            .or_insert_with(|| listed_provider(provider.clone(), supports_mcp));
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
                display_name: None,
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

    /// Launch specs received by [`AgentConnector::start`], oldest first.
    #[must_use]
    pub fn launches(&self) -> Vec<LaunchSpec> {
        lock(&self.launches).clone()
    }

    /// Publishes `usage` on the session sink after each successful start.
    pub fn emit_account_usage_on_start(&self, usage: AccountUsage) {
        *lock(&self.usage_on_start) = Some(usage);
    }
}

#[async_trait::async_trait]
impl AgentConnector for FakeConnector {
    async fn start(
        &self,
        spec: LaunchSpec,
        sink: Arc<dyn EventSink>,
    ) -> AppResult<Arc<dyn AgentSession>> {
        if let Some(info) = lock(&self.providers).get(&spec.model.provider)
            && info.availability == ProviderAvailability::Planned
        {
            return Err(provider_not_supported_yet(&spec.model.provider));
        }
        let usage = lock(&self.usage_on_start).clone();
        if let Some(usage) = usage {
            sink.account_usage(usage).await;
        }
        let resumed = spec.resume_session.clone();
        let agent_id = spec.agent_id;
        lock(&self.launches).push(spec);
        self.resume.check(resumed.is_some())?;
        let id = if let Some(id) = resumed {
            id
        } else {
            let n = self.next_session.fetch_add(1, Ordering::SeqCst) + 1;
            SessionId::new(format!("fake-session-{n}"))
                .map_err(|err| AppError::Provider(err.to_string()))?
        };
        let session = Arc::new(FakeSession {
            id,
            sink,
            record: Mutex::new(FakeSessionRecord::default()),
            pid: Mutex::new(self.resume.next_pid()),
            fail_next_prompt: Mutex::new(false),
            fail_next_cancel: Mutex::new(false),
            fail_next_answer: Mutex::new(false),
            held_prompt: Mutex::new(None),
            fail_next_set_permission_mode: Mutex::new(false),
            delay_next_set_permission_mode: Mutex::new(None),
            fail_next_set_model: Mutex::new(false),
            hang_close: Mutex::new(false),
            hold_cancelled_turn: Mutex::new(false),
            steering: Mutex::new(None),
        });
        lock(&self.sessions).insert(agent_id, Arc::clone(&session));
        Ok(session as Arc<dyn AgentSession>)
    }

    async fn check(&self, provider: &ProviderId) -> ProviderHealth {
        if let Some(info) = lock(&self.providers).get(provider)
            && info.availability == ProviderAvailability::Planned
        {
            return ProviderHealth {
                provider: provider.clone(),
                installed: false,
                version: None,
                logged_in: None,
                problems: vec!["not supported yet".into()],
                fix_hint: None,
            };
        }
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
        if let Some(info) = lock(&self.providers).get(provider) {
            return info.supports_mcp;
        }
        !lock(&self.no_mcp).contains(provider)
    }

    fn compaction_signal(&self, provider: &ProviderId) -> bool {
        lock(&self.compaction).contains(provider)
    }

    fn supports_resume(&self, provider: &ProviderId) -> bool {
        self.resume.supports(provider)
    }

    fn providers(&self) -> Vec<ProviderInfo> {
        lock(&self.providers).values().cloned().collect()
    }

    fn models(&self, provider: &ProviderId) -> AppResult<Vec<ModelOption>> {
        if let Some(info) = lock(&self.providers).get(provider)
            && info.availability == ProviderAvailability::Planned
        {
            return Ok(Vec::new());
        }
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

fn listed_provider(id: ProviderId, supports_mcp: bool) -> ProviderInfo {
    ProviderInfo {
        display_name: id.as_str().to_owned(),
        id,
        supports_mcp,
        availability: ProviderAvailability::Available,
        skills_dir: None,
        env_deny: None,
    }
}
