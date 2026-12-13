//! Shared compose/relay helpers for the `as-daemon` integration tests.
//!
//! Not every test binary that pulls this in via `mod common;` uses every helper here, since
//! each binary covers a different slice (smoke, mailbox delivery, coordinator MCP); that is
//! expected for a shared test-support module, not dead code in the ordinary sense.
#![allow(dead_code)]
#![allow(unused_imports)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod mcp;

pub(crate) use mcp::{call_tool, tool_text};

use as_daemon::{ComposeOptions, Config, compose};
use as_protocol::{
    AgentEventKind, AgentKind, ClientMessage, Command, CommandOutput, Event, ModelChoice, NewAgent,
    Outcome, PROTOCOL_VERSION, PermissionMode, RequestId, ServerMessage,
};
use as_runtime::testing::init_git_repo;
use as_server::testing::{
    connect, expect_project_response, expect_welcome, recv_server_timeout, send_client,
    send_request,
};
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

pub(crate) fn fake_binary() -> PathBuf {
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

pub(crate) fn make_git_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    init_git_repo(dir.path());
    dir
}

pub(crate) fn compose_options(data: &tempfile::TempDir, token: &str) -> ComposeOptions {
    compose_options_with_script(data.path().to_path_buf(), token, None)
}

pub(crate) fn compose_options_with_script(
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

pub(crate) fn relay_agent(name: &str, kind: AgentKind) -> NewAgent {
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

pub(crate) struct RelayServer {
    pub(crate) addr: std::net::SocketAddr,
    pub(crate) mcp_tokens: Arc<as_mcp::TokenRegistry>,
    pub(crate) mcp_router: axum::Router,
}

pub(crate) async fn start_relay_server(
    data_dir: PathBuf,
    token: &str,
    script_path: PathBuf,
) -> RelayServer {
    let options = compose_options_with_script(data_dir, token, Some(script_path));
    let composed = compose(options).await.expect("compose");

    let mcp_tokens = Arc::clone(&composed.mcp_tokens);
    let (router, listener) = composed.into_router_and_listener();
    let mcp_router = router.clone();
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

/// Creates a project over `/ui` using a fresh git dir, and returns it with the git dir kept
/// alive (the caller must keep the returned `TempDir` alive for as long as the project's
/// worktree/session use needs a real repo on disk).
pub(crate) async fn create_project(
    ws: &mut as_server::testing::WsStream,
    name: &str,
) -> (tempfile::TempDir, as_protocol::ProjectId) {
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    send_request(
        ws,
        RequestId(1),
        Command::CreateProject {
            name: name.to_owned(),
            path,
        },
    )
    .await;
    let project_id = expect_project_response(ws, RequestId(1)).await;
    (git, project_id)
}

pub(crate) async fn hello_and_welcome(ws: &mut as_server::testing::WsStream, token: &str) {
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

/// Starts a relay server for `script_path`, opens a `/ui` websocket to it, and completes the
/// `Hello`/`Welcome` handshake — the bootstrap every relay-based test needs before issuing its
/// first command.
pub(crate) async fn connect_relay(
    data_dir: PathBuf,
    token: &str,
    script_path: PathBuf,
) -> (RelayServer, as_server::testing::WsStream) {
    let relay = start_relay_server(data_dir, token, script_path).await;
    let mut ws = connect(&format!("ws://{}/ui", relay.addr)).await;
    hello_and_welcome(&mut ws, token).await;
    (relay, ws)
}

/// Writes a fake-agent script JSON value to `path`.
pub(crate) fn write_script(path: &std::path::Path, script: &serde_json::Value) {
    std::fs::write(path, script.to_string()).expect("write fake-agent script");
}

/// The two-update sequence a fake-agent script turn ends with when it should echo `marker`
/// back as assistant text and then finish the turn normally.
pub(crate) fn ack_marker_updates(marker: &str) -> serde_json::Value {
    serde_json::json!([
        {"type": "assistant_text", "text": format!("ack {marker}")},
        {"type": "turn_finished", "stop_reason": "end_turn"},
    ])
}

/// Sends `command`, waiting for its `Done` response while also capturing the first
/// `AssistantText` event for `expect_agent` observed meanwhile (the two can arrive in either
/// order, since the provider's own reply travels over a separate subprocess round trip from the
/// `Done` ack). `expect_agent` is `None` only when the target agent does not exist yet (for
/// example a coordinator's own bootstrap turn): the only agent live in the project at that point
/// is the one being created, so any `AssistantText` is unambiguously its own.
///
/// Any other event seen while waiting (for example a different agent's own turn finishing
/// concurrently) is pushed onto `backlog` rather than dropped, so a later call — typically
/// [`assert_marker_delivered`] — can still see it instead of losing it to this read loop.
///
/// Used to pull a real MCP bearer token out of the fake provider's own echo (see
/// `UpdateScript::EchoMcpToken`) instead of reaching into the daemon's token registry.
pub(crate) async fn send_and_capture_echo(
    ws: &mut as_server::testing::WsStream,
    request_id: RequestId,
    command: Command,
    expect_agent: Option<&as_protocol::AgentId>,
    backlog: &mut VecDeque<ServerMessage>,
) -> String {
    send_request(ws, request_id, command).await;
    let mut done = false;
    let mut echoed = None;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while (!done || echoed.is_none()) && tokio::time::Instant::now() < deadline {
        let Some(message) = recv_server_timeout(ws, Duration::from_millis(500)).await else {
            continue;
        };
        match message {
            ServerMessage::Response {
                id,
                outcome:
                    Outcome::Success {
                        output: CommandOutput::Done,
                    },
            } => {
                assert_eq!(id, request_id);
                done = true;
            }
            ServerMessage::Response {
                outcome: Outcome::Failure { error },
                ..
            } => panic!("command failed: {error:?}"),
            ServerMessage::Event {
                event: Event::AgentEventAppended { event },
            } => {
                let matches_agent = expect_agent.is_none_or(|agent| *agent == event.agent_id);
                match (&event.kind, echoed.is_none() && matches_agent) {
                    (AgentEventKind::AssistantText { text }, true) => {
                        echoed = Some(text.clone());
                    }
                    _ => backlog.push_back(ServerMessage::Event {
                        event: Event::AgentEventAppended { event },
                    }),
                }
            }
            other => backlog.push_back(other),
        }
    }
    assert!(done, "command should have completed within the deadline");
    echoed.expect("expected an echoed assistant-text event carrying the mcp bearer token")
}

/// Polls the UI event stream until `agent`'s timeline carries an `AssistantText` event
/// containing `inbox_marker`, or a 5s deadline elapses. Checks `backlog` (events an earlier
/// [`send_and_capture_echo`] call saw but did not need) before reading any more from the
/// socket, since the marker may have already arrived while that call was still waiting on its
/// own event.
pub(crate) async fn assert_marker_delivered(
    ws: &mut as_server::testing::WsStream,
    agent: &as_protocol::Agent,
    inbox_marker: &str,
    backlog: &mut VecDeque<ServerMessage>,
) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    let mut delivered = false;
    while !delivered {
        let message = if let Some(message) = backlog.pop_front() {
            message
        } else if tokio::time::Instant::now() < deadline {
            let Some(message) = recv_server_timeout(ws, Duration::from_millis(500)).await else {
                continue;
            };
            message
        } else {
            break;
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
