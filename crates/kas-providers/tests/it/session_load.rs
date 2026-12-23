//! `session/load`: resuming a provider session after sleep (fake ACP agent, no real LLM).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::fake_session::{
    RecordingSink, logged_fake_connector, logged_spec, wait_for_text_and_end_turn,
};
use kas_app::{AgentConnector, AgentSession, AppError, EventSink, McpEndpoint, PromptInput};
use kas_domain::{AgentEventKind, ProviderId, SessionId};
use std::sync::Arc;
use std::time::Duration;

#[cfg(unix)]
const GONE_WITHIN: Duration = Duration::from_secs(5);

struct Harness {
    connector: kas_providers::AcpConnector,
    config_log: tempfile::NamedTempFile,
    _state: tempfile::TempDir,
}

fn harness(extra_env: &[(&str, String)]) -> Harness {
    let state = tempfile::tempdir().expect("state dir");
    let mut env = vec![("FAKE_ACP_STATE_DIR", state.path().display().to_string())];
    env.extend(extra_env.iter().map(|(k, v)| (*k, v.clone())));
    let (connector, config_log) = logged_fake_connector("claude", "basic.json", &env);
    Harness {
        connector,
        config_log,
        _state: state,
    }
}

async fn start(
    harness: &Harness,
    resume: Option<&str>,
) -> (Arc<dyn AgentSession>, Arc<RecordingSink>) {
    let (session, sink) = try_start(harness, resume).await;
    (session.expect("start"), sink)
}

async fn try_start(
    harness: &Harness,
    resume: Option<&str>,
) -> (
    kas_app::AppResult<Arc<dyn AgentSession>>,
    Arc<RecordingSink>,
) {
    let mut spec = logged_spec("claude", "haiku");
    spec.resume_session = resume.map(|id| SessionId::new(id).expect("id"));
    let sink = RecordingSink::new();
    let result = harness
        .connector
        .start(spec, Arc::clone(&sink) as Arc<dyn EventSink>)
        .await;
    (result, sink)
}

fn model_lines(harness: &Harness) -> usize {
    std::fs::read_to_string(harness.config_log.path())
        .expect("config log")
        .lines()
        .filter(|line| line.contains("\"configId\":\"model\""))
        .count()
}

#[tokio::test]
async fn resume_keeps_the_id_drops_replay_and_reapplies_the_model() {
    let harness = harness(&[]);
    let (first, sink) = start(&harness, None).await;
    first
        .prompt(PromptInput::text("hello"))
        .await
        .expect("prompt");
    wait_for_text_and_end_turn(&sink, "hi").await;
    let id = first.session_id().as_str().to_owned();
    first.close().await.expect("close");

    let (resumed, sink) = start(&harness, Some(&id)).await;
    assert_eq!(resumed.session_id().as_str(), id);
    assert_eq!(
        model_lines(&harness),
        2,
        "model set after new and after load"
    );
    resumed
        .prompt(PromptInput::text("again"))
        .await
        .expect("follow-up prompt");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let events = sink.events().await;
    assert!(
        events.iter().all(|event| !matches!(
            event,
            AgentEventKind::AssistantText { text } if text.contains("replayed")
        )),
        "replayed history leaked into events: {events:?}"
    );
    resumed.close().await.expect("close");
}

#[cfg(unix)]
#[tokio::test]
async fn unknown_session_id_fails_with_provider_error_and_kills_the_tree() {
    let dir = tempfile::tempdir().expect("tempdir");
    let pid_file = dir.path().join("sleeper.pid");
    let harness = harness(&[("FAKE_ACP_SLEEPER_PID_FILE", pid_file.display().to_string())]);
    let (result, sink) = try_start(&harness, Some("no-such-session")).await;
    let Err(AppError::Provider(message)) = result else {
        panic!("expected a provider error");
    };
    assert!(message.starts_with("session/load failed:"), "{message}");
    assert!(sink.events().await.is_empty(), "no events on failure");
    let sleeper = crate::common::read_sleeper_pid(&pid_file).await;
    crate::common::assert_gone(sleeper, GONE_WITHIN).await;
}

#[tokio::test]
async fn agent_without_load_support_fails_with_provider_error() {
    // No FAKE_ACP_STATE_DIR: the fake agent does not advertise loadSession.
    let (connector, _log) = logged_fake_connector("claude", "basic.json", &[]);
    let mut spec = logged_spec("claude", "haiku");
    spec.resume_session = Some(SessionId::new("sess-1").expect("id"));
    let sink: Arc<dyn EventSink> = RecordingSink::new();
    let Err(AppError::Provider(message)) = connector.start(spec, sink).await else {
        panic!("expected a provider error");
    };
    assert!(message.starts_with("session/load failed:"), "{message}");
}

#[test]
fn supports_resume_follows_the_profile_kind() {
    let profile = |name: &str| {
        kas_providers::ProviderProfile::new(
            ProviderId::new(name).expect("id"),
            crate::fake_session::fake_bin(),
            Vec::new(),
            std::collections::BTreeMap::new(),
        )
    };
    let mut registry = kas_providers::ProviderRegistry::new();
    registry.insert(profile("acp-load").with_supports_load(true));
    registry.insert(profile("acp-plain"));
    registry.insert(profile("headless").with_acp_available(false));
    let routing = kas_providers::RoutingConnector::new(registry);
    let supports = |name: &str| routing.supports_resume(&ProviderId::new(name).expect("id"));
    assert!(supports("acp-load"));
    assert!(!supports("acp-plain"));
    assert!(supports("headless"));
    assert!(!supports("not-a-provider"));
}

#[tokio::test]
async fn load_sends_the_same_mcp_servers_and_directories_as_new() {
    let mcp_log = tempfile::NamedTempFile::new().expect("mcp log");
    let dirs_log = tempfile::NamedTempFile::new().expect("dirs log");
    let harness = harness(&[
        ("FAKE_ACP_MCP_LOG", mcp_log.path().display().to_string()),
        ("FAKE_ACP_DIRS_LOG", dirs_log.path().display().to_string()),
    ]);
    let launch = |resume: Option<&str>| {
        let mut spec = logged_spec("claude", "haiku");
        spec.resume_session = resume.map(|id| SessionId::new(id).expect("id"));
        spec.mcp = Some(McpEndpoint {
            url: "http://127.0.0.1:9/mcp".into(),
            bearer_token: "session-bearer".into(),
        });
        spec.extra_dirs = vec![std::path::PathBuf::from("/wt/frontend")];
        spec
    };
    let sink = || RecordingSink::new() as Arc<dyn EventSink>;
    let first = harness
        .connector
        .start(launch(None), sink())
        .await
        .expect("start");
    let id = first.session_id().as_str().to_owned();
    first.close().await.expect("close");
    let resumed = harness
        .connector
        .start(launch(Some(&id)), sink())
        .await
        .expect("resume");
    resumed.close().await.expect("close");

    let mcp = std::fs::read_to_string(mcp_log.path()).expect("mcp log");
    let lines: Vec<&str> = mcp.lines().collect();
    assert_eq!(lines.len(), 2, "{mcp}");
    assert!(lines[0].contains("\"name\":\"kas\""), "{mcp}");
    assert_eq!(lines[0], lines[1], "mcpServers differ between new and load");
    let dirs = std::fs::read_to_string(dirs_log.path()).expect("dirs log");
    assert_eq!(
        dirs, "new [\"/wt/frontend\"]\nload [\"/wt/frontend\"]\n",
        "additional directories differ"
    );
}
