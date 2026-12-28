//! Agent summarizer on a scripted fake connector.

use super::support::fixture;
use kas_app::ports::{
    AgentConnector, AgentSession, EventSink, LaunchPrep, LaunchSpec, PermissionPrompt,
    ProviderHealth, ProviderInfo, Summarizer, SummaryRequest,
};
use kas_app::services::AgentSummarizer;
use kas_app::testing::{FakeConnector, FakeSession, FakeSettingsRepo};
use kas_app::{AppError, AppResult, EventBus, SettingsService};
use kas_domain::{AgentEventKind, ModelDefaults, StopReason};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Copy)]
enum Script {
    Text,
    Empty,
    Hang,
    Permission,
}

struct Scripted {
    inner: FakeConnector,
    script: Script,
    last: Mutex<Option<Arc<FakeSession>>>,
}

impl Scripted {
    fn new(script: Script) -> Self {
        Self {
            inner: FakeConnector::new(),
            script,
            last: Mutex::new(None),
        }
    }

    fn last_session(&self) -> Arc<FakeSession> {
        self.last.lock().expect("lock").clone().expect("session")
    }
}

#[async_trait::async_trait]
impl AgentConnector for Scripted {
    async fn start(
        &self,
        spec: LaunchSpec,
        sink: Arc<dyn EventSink>,
    ) -> AppResult<Arc<dyn AgentSession>> {
        let session = self.inner.start(spec, sink).await?;
        let fake = self
            .inner
            .session(self.inner.launches().last().expect("launch").agent_id)
            .expect("fake");
        *self.last.lock().expect("lock") = Some(Arc::clone(&fake));
        let script = self.script;
        let runner = Arc::clone(&fake);
        tokio::spawn(async move {
            loop {
                if !runner.record().prompts.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            play(script, runner.as_ref()).await;
        });
        Ok(session)
    }

    async fn check(&self, provider: &kas_domain::ProviderId) -> ProviderHealth {
        self.inner.check(provider).await
    }

    fn providers(&self) -> Vec<ProviderInfo> {
        self.inner.providers()
    }

    fn models(
        &self,
        provider: &kas_domain::ProviderId,
    ) -> AppResult<Vec<kas_app::ports::ModelOption>> {
        self.inner.models(provider)
    }
}

async fn play(script: Script, session: &FakeSession) {
    match script {
        Script::Hang => {}
        Script::Empty => session.emit_turn_finished().await,
        Script::Text => {
            session
                .emit(AgentEventKind::AssistantText {
                    text: "folder ".into(),
                })
                .await;
            session
                .emit(AgentEventKind::AssistantText {
                    text: "summary".into(),
                })
                .await;
            session.emit_turn_finished().await;
        }
        Script::Permission => {
            let prompt = PermissionPrompt {
                tool_title: "read".into(),
                description: "read a file".into(),
                options: Vec::new(),
                mcp_server: None,
                paths: Vec::new(),
            };
            let denied = session.request_permission(prompt).await;
            assert!(denied.is_err());
            session
                .emit(AgentEventKind::AssistantText {
                    text: "no tools".into(),
                })
                .await;
            session
                .emit(AgentEventKind::TurnFinished {
                    stop_reason: StopReason::EndTurn,
                })
                .await;
        }
    }
}

async fn summarizer(
    script: Script,
    timeout: Duration,
) -> (FixtureLike, AgentSummarizer, Arc<Scripted>) {
    let fx = fixture().await;
    let connector = Arc::new(Scripted::new(script));
    let settings = Arc::new(load_settings(&fx, &connector).await);
    let summarizer = AgentSummarizer::with_timeout(
        fx.deps.clone(),
        settings,
        Arc::clone(&connector) as Arc<dyn AgentConnector>,
        timeout,
    );
    (
        FixtureLike {
            project: fx.project,
            repo: fx.repo,
        },
        summarizer,
        connector,
    )
}

async fn load_settings(fx: &super::support::Fixture, connector: &Arc<Scripted>) -> SettingsService {
    SettingsService::load(
        Arc::new(FakeSettingsRepo::new()),
        Arc::clone(connector) as Arc<dyn AgentConnector>,
        Arc::clone(&fx.deps.bus) as Arc<dyn EventBus>,
        ModelDefaults {
            worker: kas_app::testing::sample_model(),
            coordinator: kas_app::testing::sample_model(),
        },
    )
    .await
    .expect("settings")
}

struct FixtureLike {
    project: kas_domain::ProjectId,
    repo: kas_domain::RepoId,
}

fn request(fx: &FixtureLike) -> SummaryRequest {
    SummaryRequest {
        project: fx.project,
        repo: fx.repo,
        path: "src".into(),
        input: "fn alpha()".into(),
        max_words: 120,
    }
}

#[tokio::test]
async fn collects_assistant_text_until_the_turn_finishes() {
    let (fx, summarizer, connector) = summarizer(Script::Text, Duration::from_secs(2)).await;
    let text = summarizer.summarize(request(&fx)).await.expect("text");
    assert_eq!(text, "folder summary");
    assert!(connector.last_session().record().closed);
}

#[tokio::test]
async fn permission_request_is_refused() {
    let (fx, summarizer, connector) = summarizer(Script::Permission, Duration::from_secs(2)).await;
    let text = summarizer.summarize(request(&fx)).await.expect("text");
    assert_eq!(text, "no tools");
    assert!(connector.last_session().record().closed);
}

#[tokio::test]
async fn timeout_returns_provider_error_and_closes_the_session() {
    let (fx, summarizer, connector) = summarizer(Script::Hang, Duration::from_millis(40)).await;
    let err = summarizer
        .summarize(request(&fx))
        .await
        .expect_err("timeout");
    assert!(matches!(err, AppError::Provider(_)), "{err:?}");
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(connector.last_session().record().closed);
}

#[tokio::test]
async fn empty_text_is_an_error() {
    let (fx, summarizer, _) = summarizer(Script::Empty, Duration::from_secs(2)).await;
    let err = summarizer.summarize(request(&fx)).await.expect_err("empty");
    assert!(matches!(err, AppError::Provider(message) if message == "empty summary"));
}

#[tokio::test]
async fn the_project_overview_is_not_asked_for_as_a_module() {
    let (fx, summarizer, connector) = summarizer(Script::Text, Duration::from_secs(2)).await;
    let mut overview = request(&fx);
    overview.path = String::new();
    summarizer.summarize(overview).await.expect("text");
    let prompts = format!("{:?}", connector.last_session().record().prompts);
    assert!(
        prompts.contains("overview of the whole project"),
        "{prompts}"
    );
    assert!(!prompts.contains("this module"), "{prompts}");
    assert!(prompts.contains("do not address"), "{prompts}");
}

struct MarkingPrep;

#[async_trait::async_trait]
impl LaunchPrep for MarkingPrep {
    async fn prepare(&self, spec: &mut LaunchSpec) -> AppResult<()> {
        spec.binary_override = Some("/prepared/adapter".into());
        Ok(())
    }
}

#[tokio::test]
async fn a_summary_is_launched_like_a_session() {
    let mut fx = fixture().await;
    fx.deps.launch = Arc::new(MarkingPrep);
    let connector = Arc::new(Scripted::new(Script::Text));
    let settings = Arc::new(load_settings(&fx, &connector).await);
    let summarizer = AgentSummarizer::with_timeout(
        fx.deps.clone(),
        settings,
        Arc::clone(&connector) as Arc<dyn AgentConnector>,
        Duration::from_secs(2),
    );
    let asked = FixtureLike {
        project: fx.project,
        repo: fx.repo,
    };

    summarizer.summarize(request(&asked)).await.expect("text");

    let launched = connector.inner.launches().pop().expect("launch");
    assert_eq!(
        launched.binary_override.as_deref(),
        Some(std::path::Path::new("/prepared/adapter"))
    );
}
