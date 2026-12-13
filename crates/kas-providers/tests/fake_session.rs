//! End-to-end tests of [`AcpConnector`] against `fake-acp-agent`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{AgentConnector, AgentSession, EventSink, LaunchSpec, PermissionPrompt, PromptInput};
use kas_domain::{
    AgentEventKind, AgentId, ModelChoice, ModelId, PermissionMode, PermissionRequestId, ProviderId,
    SessionId, StopReason,
};
use kas_providers::AcpConnector;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use uuid::Uuid;

struct RecordingSink {
    events: Mutex<Vec<AgentEventKind>>,
    permissions: Mutex<VecDeque<(PermissionRequestId, PermissionPrompt)>>,
    next_perm: Mutex<u128>,
}

impl RecordingSink {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            events: Mutex::new(Vec::new()),
            permissions: Mutex::new(VecDeque::new()),
            next_perm: Mutex::new(1),
        })
    }

    async fn events(&self) -> Vec<AgentEventKind> {
        self.events.lock().await.clone()
    }

    async fn wait_for(
        &self,
        predicate: impl Fn(&[AgentEventKind]) -> bool,
        timeout: Duration,
    ) -> Vec<AgentEventKind> {
        let start = tokio::time::Instant::now();
        loop {
            let snapshot = self.events().await;
            if predicate(&snapshot) {
                return snapshot;
            }
            if start.elapsed() > timeout {
                return snapshot;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn pop_permission(&self) -> Option<(PermissionRequestId, PermissionPrompt)> {
        let start = tokio::time::Instant::now();
        loop {
            if let Some(item) = self.permissions.lock().await.pop_front() {
                return Some(item);
            }
            if start.elapsed() > Duration::from_secs(5) {
                return None;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

#[async_trait::async_trait]
impl EventSink for RecordingSink {
    async fn emit(&self, kind: AgentEventKind) {
        self.events.lock().await.push(kind);
    }

    async fn request_permission(&self, prompt: PermissionPrompt) -> PermissionRequestId {
        let mut next = self.next_perm.lock().await;
        let id = PermissionRequestId::from_uuid(Uuid::from_u128(*next));
        *next += 1;
        self.permissions.lock().await.push_back((id, prompt));
        id
    }
}

fn fake_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_fake-acp-agent"))
}

fn script_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/scripts")
        .join(name)
}

fn launch_spec() -> LaunchSpec {
    LaunchSpec {
        agent_id: AgentId::from_uuid(Uuid::nil()),
        model: ModelChoice {
            provider: ProviderId::new("fake").expect("fake id"),
            model: ModelId::new("fake-model").expect("model id"),
            reasoning_effort: None,
        },
        permission_mode: PermissionMode::Manual,
        cwd: std::env::temp_dir(),
        resume_session: None,
        mcp: None,
    }
}

async fn start_session(
    script: &str,
) -> (
    Arc<dyn AgentSession>,
    Arc<RecordingSink>,
    Arc<dyn AgentConnector>,
) {
    let connector = AcpConnector::fake(fake_bin())
        .expect("fake connector")
        .with_fake_script(script_path(script))
        .expect("script");
    let sink = RecordingSink::new();
    let session = connector
        .start(launch_spec(), Arc::clone(&sink) as Arc<dyn EventSink>)
        .await
        .expect("start session");
    (session, sink, Arc::new(connector))
}

fn has_assistant_text(events: &[AgentEventKind], expected: &str) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            AgentEventKind::AssistantText { text } if text == expected
        )
    })
}

fn has_turn_finished(events: &[AgentEventKind], reason: StopReason) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            AgentEventKind::TurnFinished { stop_reason } if *stop_reason == reason
        )
    })
}

async fn wait_for_text_and_end_turn(sink: &RecordingSink, text: &str) -> Vec<AgentEventKind> {
    let expected = text.to_owned();
    sink.wait_for(
        move |events| {
            has_assistant_text(events, &expected) && has_turn_finished(events, StopReason::EndTurn)
        },
        Duration::from_secs(5),
    )
    .await
}

#[tokio::test]
async fn fake_session_basic() {
    let (session, sink, _connector) = start_session("basic.json").await;
    assert_eq!(session.session_id(), SessionId::new("sess-1").unwrap());
    session
        .prompt(PromptInput {
            text: "say hello please".into(),
        })
        .await
        .expect("prompt");
    let events = wait_for_text_and_end_turn(&sink, "hi").await;
    assert!(has_assistant_text(&events, "hi"), "events: {events:?}");
    assert!(
        has_turn_finished(&events, StopReason::EndTurn),
        "events: {events:?}"
    );
    session.close().await.expect("close");
}

#[tokio::test]
async fn fake_session_permission() {
    let (session, sink, _connector) = start_session("permission.json").await;
    session
        .prompt(PromptInput {
            text: "please edit the file".into(),
        })
        .await
        .expect("prompt");
    let (request_id, prompt) = sink.pop_permission().await.expect("permission prompt");
    assert_eq!(prompt.tool_title, "Edit");
    assert_eq!(prompt.description, "Write file");
    session
        .answer_permission(request_id, "allow-once")
        .await
        .expect("answer");
    let events = wait_for_text_and_end_turn(&sink, "done").await;
    assert!(has_assistant_text(&events, "done"), "events: {events:?}");
    session.close().await.expect("close");
}

#[tokio::test]
async fn fake_session_cancel() {
    let (session, sink, _connector) = start_session("cancel.json").await;
    session
        .prompt(PromptInput {
            text: "run a long turn".into(),
        })
        .await
        .expect("prompt");
    tokio::time::sleep(Duration::from_millis(80)).await;
    session.cancel().await.expect("cancel");
    let events = sink
        .wait_for(
            |events| has_turn_finished(events, StopReason::Cancelled),
            Duration::from_secs(5),
        )
        .await;
    assert!(
        has_turn_finished(&events, StopReason::Cancelled),
        "expected cancelled finish, events: {events:?}"
    );
    session.close().await.expect("close");
}

#[tokio::test]
async fn check_fake_and_unknown() {
    let connector = AcpConnector::fake(fake_bin()).expect("fake connector");
    let fake = ProviderId::new("fake").unwrap();
    let health = connector.check(&fake).await;
    assert!(health.installed);
    assert_eq!(health.version.as_deref(), Some("fake"));
    assert_eq!(health.logged_in, Some(true));
    let unknown = ProviderId::new("nope").unwrap();
    let missing = connector.check(&unknown).await;
    assert!(!missing.installed);
    assert_ne!(missing.problems.len(), 0);
}

#[tokio::test]
async fn set_permission_mode_sends_claude_mode_config() {
    let config_log = tempfile::NamedTempFile::new().expect("config log");
    let mut env = std::collections::BTreeMap::new();
    env.insert(
        "FAKE_ACP_SCRIPT".to_owned(),
        script_path("basic.json").display().to_string(),
    );
    env.insert(
        "FAKE_ACP_CONFIG_LOG".to_owned(),
        config_log.path().display().to_string(),
    );
    let profile = kas_providers::ProviderProfile::new(
        ProviderId::new("claude").expect("claude id"),
        fake_bin(),
        Vec::new(),
        env,
    );
    let mut registry = kas_providers::ProviderRegistry::new();
    registry.insert(profile);
    let connector = AcpConnector::new(registry);
    let sink = RecordingSink::new();
    let mut spec = launch_spec();
    spec.model.provider = ProviderId::new("claude").expect("claude id");
    spec.model.model = ModelId::new("haiku").expect("model");
    spec.permission_mode = PermissionMode::Manual;
    let session = connector
        .start(spec, Arc::clone(&sink) as Arc<dyn EventSink>)
        .await
        .expect("start session");
    // Wait for session/new + initial set_config_option(model/mode) to land.
    tokio::time::sleep(Duration::from_millis(200)).await;
    session
        .set_permission_mode(PermissionMode::Auto)
        .await
        .expect("set mode");
    tokio::time::sleep(Duration::from_millis(200)).await;
    let log = std::fs::read_to_string(config_log.path()).expect("read config log");
    let mode_lines: Vec<&str> = log
        .lines()
        .filter(|line| line.contains("\"configId\":\"mode\""))
        .collect();
    assert!(
        mode_lines
            .iter()
            .any(|line| line.contains("\"value\":\"auto\"")),
        "expected mode=auto in config log, got:\n{log}"
    );
    assert!(
        mode_lines
            .iter()
            .any(|line| line.contains("\"value\":\"default\"")),
        "expected initial mode=default from Manual spawn, got:\n{log}"
    );
    session.close().await.expect("close");
}

#[tokio::test]
async fn set_permission_mode_sends_cursor_mode_config() {
    let config_log = tempfile::NamedTempFile::new().expect("config log");
    let mut env = std::collections::BTreeMap::new();
    env.insert(
        "FAKE_ACP_SCRIPT".to_owned(),
        script_path("basic.json").display().to_string(),
    );
    env.insert(
        "FAKE_ACP_CONFIG_LOG".to_owned(),
        config_log.path().display().to_string(),
    );
    let profile = kas_providers::ProviderProfile::new(
        ProviderId::new("cursor").expect("cursor id"),
        fake_bin(),
        Vec::new(),
        env,
    );
    let mut registry = kas_providers::ProviderRegistry::new();
    registry.insert(profile);
    let connector = AcpConnector::new(registry);
    let sink = RecordingSink::new();
    let mut spec = launch_spec();
    spec.model.provider = ProviderId::new("cursor").expect("cursor id");
    spec.model.model = ModelId::new("default").expect("model");
    spec.permission_mode = PermissionMode::Manual;
    let session = connector
        .start(spec, Arc::clone(&sink) as Arc<dyn EventSink>)
        .await
        .expect("start session");
    tokio::time::sleep(Duration::from_millis(200)).await;
    session
        .set_permission_mode(PermissionMode::AcceptEdits)
        .await
        .expect("set mode");
    tokio::time::sleep(Duration::from_millis(200)).await;
    let log = std::fs::read_to_string(config_log.path()).expect("read config log");
    assert!(
        log.lines().any(|line| {
            line.contains("\"configId\":\"mode\"") && line.contains("\"value\":\"agent\"")
        }),
        "expected mode=agent for Cursor AcceptEdits, got:\n{log}"
    );
    session.close().await.expect("close");
}
