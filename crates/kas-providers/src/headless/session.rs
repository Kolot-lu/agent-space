//! Live headless session: one CLI process per prompt.

use crate::error::{ProviderError, ProviderResult, into_app_result};
use crate::headless::parse::{extract_session_id, parse_headless_ndjson_at};
use crate::profile::ProviderProfile;
use kas_app::{AgentSession, AppError, AppResult, EventSink, ProcessEnv, PromptInput};
use kas_domain::{AgentEventKind, PermissionMode, PermissionRequestId, SessionId, StopReason};
use std::process::Stdio as StdStdio;
use std::sync::{Arc, Mutex as StdMutex};
use time::{OffsetDateTime, UtcOffset};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use uuid::Uuid;

pub(super) struct HeadlessSession {
    session_id: StdMutex<SessionId>,
    profile: ProviderProfile,
    cwd: std::path::PathBuf,
    sink: Arc<dyn EventSink>,
    child: Mutex<Option<Child>>,
    extra_env: ProcessEnv,
    binary_override: Option<std::path::PathBuf>,
    local_offset: UtcOffset,
}

impl HeadlessSession {
    pub(super) fn new(
        profile: ProviderProfile,
        cwd: std::path::PathBuf,
        sink: Arc<dyn EventSink>,
        initial_session: SessionId,
        extra_env: ProcessEnv,
        binary_override: Option<std::path::PathBuf>,
        local_offset: UtcOffset,
    ) -> Self {
        Self {
            session_id: StdMutex::new(initial_session),
            profile,
            cwd,
            sink,
            child: Mutex::new(None),
            extra_env,
            binary_override,
            local_offset,
        }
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
        let mut command = Command::new(&binary);
        command
            .args(self.profile.headless_args())
            .arg(&prompt)
            .envs(
                self.profile
                    .env()
                    .iter()
                    .map(|(key, value)| (key.as_str(), value.as_str())),
            )
            .envs(self.extra_env.iter())
            .current_dir(&self.cwd)
            .stdin(StdStdio::null())
            .stdout(StdStdio::piped())
            .stderr(StdStdio::piped())
            .kill_on_drop(true);
        if let Some(resume) = self.resume_arg() {
            command.arg("--resume").arg(resume);
        }
        let mut child = command
            .spawn()
            .map_err(|err| ProviderError::runtime(format!("spawn headless process: {err}")))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| ProviderError::runtime("headless stdout pipe missing"))?;
        if let Some(stderr) = child.stderr.take() {
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(_line)) = lines.next_line().await {}
            });
        }
        *self.child.lock().await = Some(child);
        let mut lines = BufReader::new(stdout).lines();
        let mut collected = String::new();
        while let Some(line) = lines
            .next_line()
            .await
            .map_err(|err| ProviderError::runtime(format!("read headless stdout: {err}")))?
        {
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
        let mut guard = self.child.lock().await;
        if let Some(mut child) = guard.take() {
            let status = child
                .wait()
                .await
                .map_err(|err| ProviderError::runtime(format!("wait headless process: {err}")))?;
            self.sink
                .emit(AgentEventKind::Exited {
                    exit_code: status.code(),
                })
                .await;
            if !status.success() {
                return Err(ProviderError::provider(format!(
                    "headless process exited with {:?}",
                    status.code()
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
        let mut guard = self.child.lock().await;
        if let Some(mut child) = guard.take() {
            let _ = child.kill().await;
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
            .and_then(|guard| guard.as_ref().and_then(Child::id))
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
}
