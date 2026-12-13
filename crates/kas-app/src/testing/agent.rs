//! In-memory [`AgentConnector`] / [`AgentSession`] / [`Workspace`] doubles for service tests.

use crate::ports::{
    AgentConnector, AgentSession, EventSink, LaunchSpec, ModelOption, PermissionPrompt,
    ProviderHealth, ProviderInfo, Workspace,
};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{
    AgentId, AgentName, ModelId, PermissionMode, ProjectId, ProviderId, ReasoningEffort, SessionId,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Records prompts, cancels, permission answers and closes for one fake session.
#[derive(Clone, Default)]
pub struct FakeSessionRecord {
    /// Texts passed to [`AgentSession::prompt`].
    pub prompts: Vec<String>,
    /// How many times [`AgentSession::cancel`] was called.
    pub cancels: u32,
    /// `(request_id, option_id)` pairs from [`AgentSession::answer_permission`].
    pub answers: Vec<(kas_domain::PermissionRequestId, String)>,
    /// Modes passed to [`AgentSession::set_permission_mode`].
    pub permission_modes: Vec<PermissionMode>,
    /// Whether [`AgentSession::close`] was called.
    pub closed: bool,
}

/// Controllable live session that forwards timeline events through the sink from `start`.
pub struct FakeSession {
    id: SessionId,
    sink: Arc<dyn EventSink>,
    record: Mutex<FakeSessionRecord>,
    fail_next_prompt: Mutex<bool>,
    fail_next_set_permission_mode: Mutex<bool>,
}

impl FakeSession {
    /// Snapshot of recorded session calls.
    #[must_use]
    pub fn record(&self) -> FakeSessionRecord {
        lock(&self.record).clone()
    }

    /// Makes the next [`AgentSession::prompt`] call fail with the same error
    /// `kas-providers::acp` returns when a turn is already running, to exercise callers' race
    /// fallbacks (for example [`crate::CoordinatorService::send`]).
    pub fn fail_next_prompt(&self) {
        *lock(&self.fail_next_prompt) = true;
    }

    /// Makes the next [`AgentSession::set_permission_mode`] call fail with a provider error.
    pub fn fail_next_set_permission_mode(&self) {
        *lock(&self.fail_next_set_permission_mode) = true;
    }

    /// Emits an arbitrary timeline event through the session sink.
    pub async fn emit(&self, kind: kas_domain::AgentEventKind) {
        self.sink.emit(kind).await;
    }

    /// Emits [`kas_domain::AgentEventKind::TurnFinished`] through the session sink.
    pub async fn emit_turn_finished(&self) {
        use kas_domain::{AgentEventKind, StopReason};
        self.emit(AgentEventKind::TurnFinished {
            stop_reason: StopReason::EndTurn,
        })
        .await;
    }

    /// Forwards a permission prompt to the session sink and returns the request id.
    pub async fn request_permission(
        &self,
        prompt: PermissionPrompt,
    ) -> kas_domain::PermissionRequestId {
        self.sink.request_permission(prompt).await
    }
}

#[async_trait::async_trait]
impl AgentSession for FakeSession {
    fn session_id(&self) -> SessionId {
        self.id.clone()
    }

    async fn prompt(&self, input: crate::ports::PromptInput) -> AppResult<()> {
        let mut fail = lock(&self.fail_next_prompt);
        if *fail {
            *fail = false;
            return Err(AppError::Busy("a prompt is already in flight".to_owned()));
        }
        drop(fail);
        lock(&self.record).prompts.push(input.text);
        Ok(())
    }

    async fn cancel(&self) -> AppResult<()> {
        let mut record = lock(&self.record);
        record.cancels = record.cancels.saturating_add(1);
        Ok(())
    }

    async fn answer_permission(
        &self,
        request: kas_domain::PermissionRequestId,
        option_id: &str,
    ) -> AppResult<()> {
        lock(&self.record)
            .answers
            .push((request, option_id.to_owned()));
        Ok(())
    }

    async fn close(&self) -> AppResult<()> {
        lock(&self.record).closed = true;
        Ok(())
    }

    async fn set_permission_mode(&self, mode: PermissionMode) -> AppResult<()> {
        let mut fail = lock(&self.fail_next_set_permission_mode);
        if *fail {
            *fail = false;
            return Err(AppError::Provider(
                "fake session rejected permission mode change".to_owned(),
            ));
        }
        drop(fail);
        lock(&self.record).permission_modes.push(mode);
        Ok(())
    }
}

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

/// Workspace that returns deterministic worktree paths under a root directory.
pub struct FakeWorkspace {
    root: PathBuf,
    created: Mutex<Vec<(ProjectId, String, PathBuf)>>,
}

impl FakeWorkspace {
    /// Creates a workspace that places worktrees under `root`.
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            created: Mutex::new(Vec::new()),
        }
    }

    /// Worktrees created so far: `(project, agent name, path)`.
    #[must_use]
    pub fn created(&self) -> Vec<(ProjectId, String, PathBuf)> {
        lock(&self.created).clone()
    }
}

#[async_trait::async_trait]
impl Workspace for FakeWorkspace {
    async fn create_worktree(
        &self,
        project: ProjectId,
        agent: &AgentName,
        _repo: &Path,
    ) -> AppResult<PathBuf> {
        let path = self.root.join(format!("as-{}", agent.as_str()));
        lock(&self.created).push((project, agent.as_str().to_owned(), path.clone()));
        Ok(path)
    }

    async fn remove_worktree(&self, _worktree: &Path) -> AppResult<()> {
        Ok(())
    }
}
