//! One-shot, tool-less [`Summarizer`] over [`AgentConnector`].

use crate::ports::{
    AgentConnector, AgentSession, EventSink, LaunchSpec, PermissionPrompt, PromptInput, Summarizer,
    SummaryRequest,
};
use crate::services::SettingsService;
use crate::services::lookup::load_project;
use crate::{AppError, AppResult, Deps};
use kas_domain::{AgentEventKind, AgentId, PermissionMode, PermissionRequestId, RoleName};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use uuid::Uuid;

use super::lock;

/// Role whose model settings pick the summarizer model.
pub(crate) const SUMMARIZER_ROLE: &str = "summarizer";
/// Wall-clock limit for one summarize call.
const SUMMARIZE_TIMEOUT: Duration = Duration::from_secs(120);

/// Runs a short, tool-less agent turn and returns the assistant text.
pub struct AgentSummarizer {
    deps: Deps,
    settings: Arc<SettingsService>,
    connector: Arc<dyn AgentConnector>,
    timeout: Duration,
}

impl AgentSummarizer {
    /// Summarizer that resolves the `summarizer` role and starts sessions on `connector`.
    #[must_use]
    pub fn new(
        deps: Deps,
        settings: Arc<SettingsService>,
        connector: Arc<dyn AgentConnector>,
    ) -> Self {
        Self {
            deps,
            settings,
            connector,
            timeout: SUMMARIZE_TIMEOUT,
        }
    }

    /// Same as [`Self::new`] with a shorter timeout for tests.
    #[cfg(feature = "testing")]
    #[must_use]
    pub fn with_timeout(
        deps: Deps,
        settings: Arc<SettingsService>,
        connector: Arc<dyn AgentConnector>,
        timeout: Duration,
    ) -> Self {
        Self {
            deps,
            settings,
            connector,
            timeout,
        }
    }
}

#[async_trait::async_trait]
impl Summarizer for AgentSummarizer {
    async fn summarize(&self, request: SummaryRequest) -> AppResult<String> {
        let mut spec = self.launch_spec(&request).await?;
        // The same adapter, chosen CLI and API key as any other session.
        self.deps.launch.prepare(&mut spec).await?;
        let sink = Arc::new(CollectSink::new());
        let session = self
            .connector
            .start(spec, Arc::clone(&sink) as Arc<dyn EventSink>)
            .await?;
        let outcome = self.run_turn(session.as_ref(), &sink, &request).await;
        close_session(session.as_ref()).await;
        outcome
    }
}

impl AgentSummarizer {
    async fn launch_spec(&self, request: &SummaryRequest) -> AppResult<LaunchSpec> {
        let project = load_project(&self.deps, request.project).await?;
        let cwd = project
            .repos()
            .iter()
            .find(|repo| repo.id() == request.repo)
            .map(|repo| repo.path().to_path_buf())
            .ok_or_else(|| AppError::Provider("project has no repository".into()))?;
        let role = RoleName::new(SUMMARIZER_ROLE).map_err(AppError::Domain)?;
        let model = self.settings.resolve(false, request.project, &role, None);
        Ok(LaunchSpec::new(
            AgentId::from_uuid(Uuid::now_v7()),
            model,
            PermissionMode::Manual,
            cwd,
        ))
    }

    async fn run_turn(
        &self,
        session: &dyn AgentSession,
        sink: &CollectSink,
        request: &SummaryRequest,
    ) -> AppResult<String> {
        session
            .prompt(PromptInput::text(prompt_for(request)))
            .await?;
        let finished = tokio::time::timeout(self.timeout, sink.wait_finished()).await;
        if finished.is_err() {
            return Err(AppError::Provider("summary timed out".into()));
        }
        let text = sink.text();
        if text.trim().is_empty() {
            return Err(AppError::Provider("empty summary".into()));
        }
        Ok(text)
    }
}

async fn close_session(session: &dyn AgentSession) {
    if let Err(err) = session.close().await {
        tracing::warn!(error = %err, "summary session close failed");
    }
}

fn prompt_for(request: &SummaryRequest) -> String {
    let subject = if request.path.is_empty() {
        "Write an overview of the whole project from the folder summaries and main symbols below: \
         what it is for, its main parts and how they work together."
    } else {
        "Describe what this module is for, the main types, and how it is used."
    };
    format!(
        "Write at most {} words of plain text. Do not use markdown headings. {subject} \
         The text is stored and read later as it is: state facts about the code, do not address \
         anyone, do not ask questions and do not mention what you were or were not given.\n\n{}",
        request.max_words, request.input
    )
}

/// Collects assistant text until the turn ends and refuses every permission prompt.
struct CollectSink {
    text: Mutex<String>,
    finished: AtomicBool,
    done: tokio::sync::Notify,
}

impl CollectSink {
    fn new() -> Self {
        Self {
            text: Mutex::new(String::new()),
            finished: AtomicBool::new(false),
            done: tokio::sync::Notify::new(),
        }
    }

    fn text(&self) -> String {
        lock(&self.text).clone()
    }

    async fn wait_finished(&self) {
        loop {
            if self.finished.load(Ordering::SeqCst) {
                return;
            }
            let notified = self.done.notified();
            if self.finished.load(Ordering::SeqCst) {
                return;
            }
            notified.await;
        }
    }
}

#[async_trait::async_trait]
impl EventSink for CollectSink {
    async fn emit(&self, kind: AgentEventKind) {
        match kind {
            AgentEventKind::AssistantText { text } => lock(&self.text).push_str(&text),
            AgentEventKind::TurnFinished { .. } => {
                self.finished.store(true, Ordering::SeqCst);
                self.done.notify_waiters();
            }
            _ => {}
        }
    }

    async fn request_permission(
        &self,
        _id: PermissionRequestId,
        _prompt: PermissionPrompt,
    ) -> AppResult<()> {
        Err(AppError::Provider(
            "summary session refused a permission request".into(),
        ))
    }
}
