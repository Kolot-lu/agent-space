//! In-memory [`AgentConnector`] / [`AgentSession`] / [`Workspace`] doubles for service tests.

use crate::ports::{
    AgentConnector, AgentSession, EventSink, LaunchSpec, PermissionPrompt, ProviderHealth,
    Workspace,
};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use as_domain::{AgentId, AgentName, ProjectId, ProviderId, SessionId};
use std::collections::HashMap;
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
    pub answers: Vec<(as_domain::PermissionRequestId, String)>,
    /// Whether [`AgentSession::close`] was called.
    pub closed: bool,
}

/// Controllable live session that forwards timeline events through the sink from `start`.
pub struct FakeSession {
    id: SessionId,
    sink: Arc<dyn EventSink>,
    record: Mutex<FakeSessionRecord>,
}

impl FakeSession {
    /// Snapshot of recorded session calls.
    #[must_use]
    pub fn record(&self) -> FakeSessionRecord {
        lock(&self.record).clone()
    }

    /// Emits [`as_domain::AgentEventKind::TurnFinished`] through the session sink.
    pub async fn emit_turn_finished(&self) {
        use as_domain::{AgentEventKind, StopReason};
        self.sink
            .emit(AgentEventKind::TurnFinished {
                stop_reason: StopReason::EndTurn,
            })
            .await;
    }

    /// Forwards a permission prompt to the session sink and returns the request id.
    pub async fn request_permission(
        &self,
        prompt: PermissionPrompt,
    ) -> as_domain::PermissionRequestId {
        self.sink.request_permission(prompt).await
    }
}

#[async_trait::async_trait]
impl AgentSession for FakeSession {
    fn session_id(&self) -> SessionId {
        self.id.clone()
    }

    async fn prompt(&self, input: crate::ports::PromptInput) -> AppResult<()> {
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
        request: as_domain::PermissionRequestId,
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
}

/// Connector that creates [`FakeSession`]s and keeps handles for tests.
#[derive(Default)]
pub struct FakeConnector {
    next_session: AtomicU64,
    sessions: Mutex<HashMap<AgentId, Arc<FakeSession>>>,
}

impl FakeConnector {
    /// Creates an empty connector.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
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
