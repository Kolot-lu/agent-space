//! Live headless session: one CLI process per prompt.

use crate::cli::{Caller, log_start};
use crate::error::{ProviderError, ProviderResult, into_app_result};
use crate::headless::parse::{extract_session_id, parse_headless_ndjson_at};
use crate::profile::ProviderProfile;
use crate::registry::ProviderRegistry;
use kas_app::{
    AgentSession, AppError, AppResult, EventSink, PipedProcess, ProcessEnv, ProcessSpawner,
    ProcessSpec, PromptInput, RunningProcess,
};
use kas_domain::{AgentEventKind, PermissionMode, PermissionRequestId, SessionId, StopReason};
use std::sync::{Arc, Mutex as StdMutex};
use time::{OffsetDateTime, UtcOffset};
use tokio::sync::Mutex;
use uuid::Uuid;

pub(super) struct HeadlessSession {
    session_id: StdMutex<SessionId>,
    profile: ProviderProfile,
    cwd: std::path::PathBuf,
    sink: Arc<dyn EventSink>,
    spawner: Arc<dyn ProcessSpawner>,
    /// The current turn's process; `cancel`/`close` kill its whole tree.
    child: Mutex<Option<Arc<dyn PipedProcess>>>,
    extra_env: ProcessEnv,
    binary_override: Option<std::path::PathBuf>,
    local_offset: UtcOffset,
    /// Arguments added to every turn (Claude `--settings` with `.env*` deny rules).
    extra_args: Vec<String>,
}

impl HeadlessSession {
    /// `registry` supplies the process spawner and the local UTC offset.
    pub(super) fn new(
        profile: ProviderProfile,
        cwd: std::path::PathBuf,
        sink: Arc<dyn EventSink>,
        initial_session: SessionId,
        extra_env: ProcessEnv,
        binary_override: Option<std::path::PathBuf>,
        registry: &ProviderRegistry,
    ) -> Self {
        Self {
            session_id: StdMutex::new(initial_session),
            profile,
            cwd,
            sink,
            spawner: registry.spawner(),
            child: Mutex::new(None),
            extra_env,
            binary_override,
            local_offset: registry.local_offset(),
            extra_args: Vec::new(),
        }
    }

    /// Adds arguments passed before the prompt on every turn.
    pub(super) fn with_args(mut self, args: Vec<String>) -> Self {
        self.extra_args = args;
        self
    }

    async fn run_turn(&self, prompt: String) -> ProviderResult<()> {
        {
            let guard = self.child.lock().await;
            if guard.is_some() {
                return Err(ProviderError::provider("headless turn already in progress"));
            }
        }
        let override_binary = self.binary_override.clone();
        let binary = override_binary.unwrap_or_else(|| self.profile.headless_binary().clone());
        // The settings, prompt and resume id stay out of the log.
        log_start(
            self.profile.provider(),
            Caller::Session,
            &binary,
            self.profile.headless_args(),
        );
        let mut spec = ProcessSpec::new(binary, &self.cwd)
            .args(self.profile.headless_args().iter().cloned())
            .args(self.extra_args.iter().cloned())
            .args([prompt])
            .env(
                self.profile
                    .env()
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone())),
            )
            .env(self.extra_env.iter());
        if let Some(resume) = self.resume_arg() {
            spec = spec.args(["--resume".to_owned(), resume]);
        }
        let child = self
            .spawner
            .spawn(spec)
            .await
            .map_err(|err| ProviderError::runtime(format!("spawn headless process: {err}")))?;
        *self.child.lock().await = Some(Arc::clone(&child));
        let mut collected = String::new();
        while let Some(line) = child.next_line().await {
            collected.push_str(&line);
            collected.push('\n');
            let dialect = self.profile.capabilities().limit_dialect();
            let now = OffsetDateTime::now_utc().to_offset(self.local_offset);
            for event in parse_headless_ndjson_at(&line, dialect, now) {
                self.sink.emit(event).await;
            }
        }
        if let Some(id) = extract_session_id(&collected)
            && let Ok(parsed) = SessionId::new(id)
            && let Ok(mut guard) = self.session_id.lock()
        {
            *guard = parsed;
        }
        let current = self.child.lock().await.take();
        if current.is_some() {
            let exit_code = child
                .wait()
                .await
                .map_err(|err| ProviderError::runtime(format!("wait headless process: {err}")))?;
            self.sink
                .emit(AgentEventKind::Exited {
                    exit_code: Some(exit_code),
                })
                .await;
            if exit_code != 0 {
                return Err(ProviderError::provider(format!(
                    "headless process exited with {exit_code}"
                )));
            }
        }
        Ok(())
    }

    fn resume_arg(&self) -> Option<String> {
        let Ok(guard) = self.session_id.lock() else {
            return None;
        };
        let raw = guard.as_str();
        // Placeholder ids from start() are not resumable provider sessions.
        if raw.starts_with("headless-pending-") {
            None
        } else {
            Some(raw.to_owned())
        }
    }

    async fn kill_child(&self) -> ProviderResult<()> {
        let current = self.child.lock().await.take();
        if let Some(child) = current {
            let _ = child.kill_tree().await;
            let _ = child.wait().await;
        }
        Ok(())
    }
}

/// Builds a pending session id used until the first NDJSON init/result arrives.
pub(super) fn pending_session_id() -> ProviderResult<SessionId> {
    SessionId::new(format!("headless-pending-{}", Uuid::now_v7()))
        .map_err(|err| ProviderError::provider(format!("invalid pending session id: {err}")))
}

#[async_trait::async_trait]
impl AgentSession for HeadlessSession {
    fn session_id(&self) -> SessionId {
        match self.session_id.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    fn process_id(&self) -> Option<u32> {
        // The child exists only while a turn runs; a busy lock reads as "no pid" for one scan.
        self.child
            .try_lock()
            .ok()
            .and_then(|guard| guard.as_ref().and_then(RunningProcess::pid))
    }

    async fn prompt(&self, input: PromptInput) -> AppResult<()> {
        let text = crate::attachments::headless_prompt_text(&input.text, &input.attachments).await;
        into_app_result(self.run_turn(text).await)
    }

    async fn cancel(&self) -> AppResult<()> {
        into_app_result(self.kill_child().await)?;
        self.sink
            .emit(AgentEventKind::TurnFinished {
                stop_reason: StopReason::Cancelled,
            })
            .await;
        Ok(())
    }

    async fn answer_permission(
        &self,
        _request: PermissionRequestId,
        _option_id: &str,
    ) -> AppResult<()> {
        Err(AppError::Provider(
            "headless transport does not surface ACP permission requests".to_owned(),
        ))
    }

    async fn close(&self) -> AppResult<()> {
        into_app_result(self.kill_child().await)
    }

    /// Headless does not pass permission-mode flags into the per-turn CLI, so a mid-session
    /// change is a no-op here (app-level policy still uses the stored mode).
    async fn set_permission_mode(&self, _mode: PermissionMode) -> AppResult<()> {
        Ok(())
    }

    async fn set_model(&self, _model: &kas_domain::ModelChoice) -> AppResult<()> {
        Err(AppError::Validation(
            "this provider cannot switch models live".to_owned(),
        ))
    }
}
