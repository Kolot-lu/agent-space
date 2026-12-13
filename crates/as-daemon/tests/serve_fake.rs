//! Compose + `UiServer` smoke: Hello / projects / `SpawnAgent` against a tempdir SQLite DB.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use as_daemon::{ComposeOptions, Config, compose};
use as_mcp::{McpCaller, ToolsetKind};
use as_protocol::{
    AgentEventKind, AgentKind, AgentStatus, ClientMessage, Command, CommandOutput, Event,
    ModelChoice, NewAgent, Outcome, PROTOCOL_VERSION, PermissionMode, RequestId, ServerMessage,
};
use as_runtime::testing::init_git_repo;
use as_server::testing::{
    connect, create_project_and_await_list, create_spawn_and_list_idle, expect_agent_response,
    expect_project_response, expect_welcome, recv_server, recv_server_timeout, send_client,
    send_request,
};
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::Value;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tower::ServiceExt;

fn fake_binary() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let candidate = manifest.join("../../target/debug/fake-acp-agent");
    if candidate.is_file() {
        return candidate;
    }
    if let Ok(target) = std::env::var("CARGO_TARGET_DIR") {
        let from_target = PathBuf::from(target).join("debug/fake-acp-agent");
        if from_target.is_file() {
            return from_target;
        }
    }
    PathBuf::from("fake-acp-agent")
}

fn make_git_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    init_git_repo(dir.path());
    dir
}

fn compose_options(data: &tempfile::TempDir, token: &str) -> ComposeOptions {
    compose_options_with_script(data.path().to_path_buf(), token, None)
}

fn compose_options_with_script(
    data_dir: PathBuf,
    token: &str,
    fake_script: Option<PathBuf>,
) -> ComposeOptions {
    ComposeOptions {
        config: Config::new(
            data_dir,
            token.to_owned(),
            SocketAddr::from(([127, 0, 0, 1], 0)),
            "fake".to_owned(),
        ),
        fake_binary: Some(fake_binary()),
        fake_script,
    }
}

async fn serve_composed(token: &str) -> (String, tempfile::TempDir) {
    let data = tempfile::tempdir().expect("data dir");
    let composed = compose(compose_options(&data, token))
        .await
        .expect("compose");
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let app = composed.router();
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });
    (format!("ws://{addr}/ui"), data)
}

fn hello(token: &str) -> ClientMessage {
    ClientMessage::Hello {
        protocol_version: PROTOCOL_VERSION,
        token: token.to_owned(),
        client: "as-daemon-test".into(),
    }
}

fn sample_new_agent() -> NewAgent {
    relay_agent("worker", AgentKind::Worker)
}

async fn open_session(token: &str) -> (as_server::testing::WsStream, tempfile::TempDir) {
    let (url, data) = serve_composed(token).await;
    let mut ws = connect(&url).await;
    send_client(&mut ws, &hello(token)).await;
    expect_welcome(&mut ws).await;
    (ws, data)
}

#[tokio::test]
async fn hello_create_and_list_projects() {
    let token = "test-token";
    let (mut ws, _data) = open_session(token).await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let result =
        create_project_and_await_list(&mut ws, "Demo", path, RequestId(1), RequestId(2), false)
            .await;
    assert!(
        result.listed,
        "ListProjects should contain the created project"
    );
}

#[tokio::test]
async fn hello_create_project_spawn_agent_reaches_idle() {
    let token = "test-token";
    let (mut ws, _data) = open_session(token).await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = tokio::time::timeout(
        Duration::from_secs(30),
        create_spawn_and_list_idle(&mut ws, path, sample_new_agent()),
    )
    .await
    .expect("SpawnAgent timed out");
    assert_eq!(agent.name, "worker");
    assert_eq!(agent.status, AgentStatus::Idle);
    assert_eq!(agent.model.provider, "fake");
}

#[tokio::test]
async fn doctor_fake_ok() {
    let report = as_daemon::run_doctor(Some(fake_binary()))
        .await
        .expect("doctor");
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.contains("provider fake") && line.contains("ok")),
        "lines: {:?}",
        report.lines
    );
    assert!(
        report.ok,
        "doctor should succeed when fake is ok and git exists"
    );
}

#[tokio::test]
async fn compose_writes_default_fake_script_and_runs_recovery() {
    let data = tempfile::tempdir().expect("data dir");
    let composed = compose(compose_options(&data, "token"))
        .await
        .expect("compose must call recover_after_crash successfully");
    let script = data.path().join("fake-acp-script.json");
    assert!(
        script.is_file(),
        "compose should write default fake script for serve"
    );
    drop(composed);
}

fn relay_agent(name: &str, kind: AgentKind) -> NewAgent {
    NewAgent {
        name: name.into(),
        role: "core".into(),
        kind,
        model: ModelChoice {
            provider: "fake".into(),
            model: "fake-model".into(),
            reasoning_effort: None,
        },
        permission_mode: PermissionMode::Manual,
        task: None,
    }
}

/// Writes a two-turn fake-agent script: the first turn finishes `delay_ms` after being
/// prompted with `start_marker` (so the agent is briefly `Running`); the second echoes
/// `inbox_marker` back as assistant text once prompted with it (the mailbox digest).
fn write_relay_script(path: &std::path::Path, start_marker: &str, inbox_marker: &str) {
    let script = serde_json::json!({
        "session_id": "fake-default",
        "turns": [
            {
                "on_prompt_contains": start_marker,
                "updates": [
                    {"type": "turn_finished", "stop_reason": "end_turn", "delay_ms": 300},
                ],
            },
            {
                "on_prompt_contains": inbox_marker,
                "updates": [
                    {"type": "assistant_text", "text": format!("ack {inbox_marker}")},
                    {"type": "turn_finished", "stop_reason": "end_turn"},
                ],
            },
        ],
    });
    std::fs::write(path, script.to_string()).expect("write relay script");
}

async fn await_done(ws: &mut as_server::testing::WsStream, request_id: RequestId) {
    loop {
        match recv_server(ws).await {
            ServerMessage::Response {
                id,
                outcome:
                    Outcome::Success {
                        output: CommandOutput::Done,
                    },
            } => {
                assert_eq!(id, request_id);
                return;
            }
            ServerMessage::Response {
                outcome: Outcome::Failure { error },
                ..
            } => panic!("command failed: {error:?}"),
            ServerMessage::Event { .. } => {}
            other => panic!("expected Done response, got {other:?}"),
        }
    }
}

async fn mcp_call(router: axum::Router, token: &str, body: Value) -> Value {
    let request = Request::builder()
        .method("POST")
        .uri("http://127.0.0.1/mcp")
        .header(header::HOST, "127.0.0.1")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(body.to_string()))
        .expect("build mcp request");
    let response = router.oneshot(request).await.expect("mcp oneshot");
    assert_eq!(response.status(), StatusCode::OK, "mcp call must succeed");
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("collect mcp body")
        .to_bytes();
    serde_json::from_slice(&bytes).expect("decode mcp response json")
}

fn tool_text(response: &Value) -> String {
    response
        .pointer("/result/content")
        .and_then(|content| content.as_array())
        .into_iter()
        .flatten()
        .filter_map(|block| block.get("text")?.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

struct RelayServer {
    addr: std::net::SocketAddr,
    mcp_tokens: Arc<as_mcp::TokenRegistry>,
    mcp_router: axum::Router,
}

async fn start_relay_server(data_dir: PathBuf, token: &str, script_path: PathBuf) -> RelayServer {
    let options = compose_options_with_script(data_dir, token, Some(script_path));
    let composed = compose(options).await.expect("compose");

    let mcp_tokens = Arc::clone(&composed.mcp_tokens);
    let router = composed.router();
    let mcp_router = router.clone();
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, router).await.expect("serve");
    });
    RelayServer {
        addr,
        mcp_tokens,
        mcp_router,
    }
}

async fn hello_and_welcome(ws: &mut as_server::testing::WsStream, token: &str) {
    send_client(
        ws,
        &ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            token: token.to_owned(),
            client: "as-daemon-test".into(),
        },
    )
    .await;
    expect_welcome(ws).await;
}

/// Creates a project and spawns coordinator agent A and worker agent B in it. Keeps the
/// project's git dir alive (returned) so B's later worktree/session use stays valid.
async fn spawn_relay_agents(
    ws: &mut as_server::testing::WsStream,
) -> (
    tempfile::TempDir,
    as_protocol::ProjectId,
    as_protocol::Agent,
    as_protocol::Agent,
) {
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    send_request(
        ws,
        RequestId(1),
        Command::CreateProject {
            name: "Demo".into(),
            path,
        },
    )
    .await;
    let project_id = expect_project_response(ws, RequestId(1)).await;

    send_request(
        ws,
        RequestId(2),
        Command::SpawnAgent {
            project: project_id.clone(),
            agent: relay_agent("coord", AgentKind::Coordinator),
        },
    )
    .await;
    let agent_a = expect_agent_response(ws, RequestId(2)).await;

    send_request(
        ws,
        RequestId(3),
        Command::SpawnAgent {
            project: project_id.clone(),
            agent: relay_agent("worker", AgentKind::Worker),
        },
    )
    .await;
    let agent_b = expect_agent_response(ws, RequestId(3)).await;
    (git, project_id, agent_a, agent_b)
}

fn register_sender_token(
    mcp_tokens: &as_mcp::TokenRegistry,
    project_id: &as_protocol::ProjectId,
    agent_a: &as_protocol::Agent,
) {
    mcp_tokens
        .insert(
            "tok-a",
            McpCaller {
                agent_id: as_domain::AgentId::from_str(agent_a.id.as_str()).expect("agent a id"),
                project_id: as_domain::ProjectId::from_str(project_id.as_str())
                    .expect("project id"),
                toolset: ToolsetKind::Coordinator,
            },
        )
        .expect("insert mcp token");
}

/// Sends `text` to `agent` and waits for the turn to start (`Running`), without waiting for it
/// to finish — the point is to catch the agent mid-turn before the mailbox message arrives.
async fn put_agent_mid_turn(
    ws: &mut as_server::testing::WsStream,
    agent: &as_protocol::Agent,
    text: &str,
) {
    send_request(
        ws,
        RequestId(4),
        Command::SendInput {
            agent: agent.id.clone(),
            text: text.into(),
        },
    )
    .await;
    await_done(ws, RequestId(4)).await;
}

/// Calls MCP `send_message` as `tok-a`, addressed to `agent`, with `inbox_marker` as the
/// subject; asserts the call reports one message sent.
async fn send_inbox_message(router: axum::Router, agent: &as_protocol::Agent, inbox_marker: &str) {
    let init_body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "as-daemon-test", "version": "1.0"},
        },
    });
    let _ = mcp_call(router.clone(), "tok-a", init_body).await;

    let send_body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "send_message",
            "arguments": {
                "to": format!("agent:{}", agent.id.as_str()),
                "kind": "note",
                "subject": inbox_marker,
                "body": "please read this",
            },
        },
    });
    let sent = mcp_call(router, "tok-a", send_body).await;
    let text = tool_text(&sent);
    assert!(
        text.contains("sent 1 message"),
        "send_message result: {text}"
    );
}

/// Polls the UI event stream until `agent`'s timeline carries an `AssistantText` event
/// containing `inbox_marker`, or a 5s deadline elapses.
async fn assert_marker_delivered(
    ws: &mut as_server::testing::WsStream,
    agent: &as_protocol::Agent,
    inbox_marker: &str,
) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    let mut delivered = false;
    while tokio::time::Instant::now() < deadline && !delivered {
        let Some(message) = recv_server_timeout(ws, Duration::from_millis(500)).await else {
            continue;
        };
        if let ServerMessage::Event {
            event: Event::AgentEventAppended { event },
        } = message
            && event.agent_id == agent.id
            && let AgentEventKind::AssistantText { text } = event.kind
            && text.contains(inbox_marker)
        {
            delivered = true;
        }
    }
    assert!(
        delivered,
        "agent's live session should receive the mailbox digest as a new prompt once its turn finished"
    );
}

/// Core of the P3 demo (T-29 acceptance #3): two agents spawned through the real composed
/// daemon, one `AgentService`/`MailboxService` shared by `/ui` and `/mcp`. Agent A sends a
/// mailbox message to agent B over `/mcp` while B is mid-turn (so delivery is deferred); once
/// B's turn ends, the mailbox delivers the digest into B's own live fake session as a new
/// prompt, which the fake agent echoes back — proof the message reached a live session, not a
/// dropped `NoopDeliverer`.
#[tokio::test]
async fn mcp_send_message_delivers_into_live_session_after_turn_finishes() {
    let token = "ui-token";
    let start_marker = "start-turn-29";
    let inbox_marker = "inbox-delivery-marker-29";
    let data = tempfile::tempdir().expect("data dir");
    let script_path = data.path().join("relay-script.json");
    write_relay_script(&script_path, start_marker, inbox_marker);

    let relay = start_relay_server(data.path().to_path_buf(), token, script_path).await;
    let mut ws = connect(&format!("ws://{}/ui", relay.addr)).await;
    hello_and_welcome(&mut ws, token).await;

    let (_git, project_id, agent_a, agent_b) = spawn_relay_agents(&mut ws).await;
    register_sender_token(&relay.mcp_tokens, &project_id, &agent_a);

    // Put B mid-turn before A's message arrives: delivery must wait for `on_turn_finished`,
    // not the immediate-if-idle path on send.
    put_agent_mid_turn(&mut ws, &agent_b, start_marker).await;
    send_inbox_message(relay.mcp_router, &agent_b, inbox_marker).await;

    // B's turn ends ~300ms after SendInput; the mailbox then delivers the digest as B's next
    // prompt, and the fake agent echoes the inbox marker back as assistant text.
    assert_marker_delivered(&mut ws, &agent_b, inbox_marker).await;
}
