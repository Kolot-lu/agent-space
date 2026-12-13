//! WebSocket client smoke tests for `/ui`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use as_app::testing::{FakeConnector, FakeWorkspace, memory_deps, write_bare_git_dir};
use as_app::{BroadcastEventBus, Deps, EventBus};
use as_protocol::{
    AgentKind, AgentStatus, ClientMessage, Command, ErrorCode, ModelChoice, NewAgent,
    PROTOCOL_VERSION, PermissionMode, RequestId, ServerMessage,
};
use as_server::UiServer;
use as_server::testing::{
    connect, create_project_and_await_list, create_spawn_and_list_idle, expect_welcome,
    recv_server, send_client, send_request, test_agent_service,
};
use std::sync::Arc;
use tokio::net::TcpListener;

fn test_deps(bus: Arc<dyn EventBus>) -> Deps {
    let workspace_root = std::env::temp_dir().join("as-server-ws-client-wt");
    memory_deps(
        bus,
        Arc::new(FakeConnector::new()),
        Arc::new(FakeWorkspace::new(workspace_root)),
    )
}

fn make_git_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(dir.path(), "main");
    dir
}

async fn serve(token: &str, bus: Arc<dyn EventBus>) -> String {
    let deps = test_deps(bus);
    let (agents, coordinator) = test_agent_service(deps.clone());
    let app = UiServer::new(deps, agents, coordinator, token.to_owned()).router();
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });
    format!("ws://{addr}/ui")
}

fn hello(token: &str, protocol_version: u32) -> ClientMessage {
    ClientMessage::Hello {
        protocol_version,
        token: token.to_owned(),
        client: "as-server-test".into(),
    }
}

fn sample_new_agent() -> NewAgent {
    NewAgent {
        name: "worker".into(),
        role: "core".into(),
        kind: AgentKind::Worker,
        model: ModelChoice {
            provider: "claude".into(),
            model: "opus".into(),
            reasoning_effort: None,
        },
        permission_mode: PermissionMode::Manual,
        task: None,
    }
}

async fn assert_rejected(ws: &mut as_server::testing::WsStream, code: ErrorCode) {
    let ServerMessage::Rejected { error } = recv_server(ws).await else {
        panic!("expected Rejected frame");
    };
    assert_eq!(error.code, code);
}

#[tokio::test]
async fn rejects_bad_token() {
    let url = serve("secret", Arc::new(BroadcastEventBus::new(64))).await;
    let mut ws = connect(&url).await;
    send_client(&mut ws, &hello("wrong", PROTOCOL_VERSION)).await;
    assert_rejected(&mut ws, ErrorCode::Unauthorized).await;
}

#[tokio::test]
async fn rejects_bad_version() {
    let url = serve("secret", Arc::new(BroadcastEventBus::new(64))).await;
    let mut ws = connect(&url).await;
    send_client(&mut ws, &hello("secret", PROTOCOL_VERSION + 1)).await;
    assert_rejected(&mut ws, ErrorCode::VersionMismatch).await;
}

#[tokio::test]
async fn hello_create_list_and_event_push() {
    let bus = Arc::new(BroadcastEventBus::new(64));
    let url = serve("secret", Arc::clone(&bus) as Arc<dyn EventBus>).await;
    let mut ws = connect(&url).await;
    send_client(&mut ws, &hello("secret", PROTOCOL_VERSION)).await;
    match recv_server(&mut ws).await {
        ServerMessage::Welcome {
            protocol_version,
            daemon_version,
        } => {
            assert_eq!(protocol_version, PROTOCOL_VERSION);
            assert_ne!(daemon_version, "");
        }
        other => panic!("expected welcome, got {other:?}"),
    }

    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let result =
        create_project_and_await_list(&mut ws, "Demo", path, RequestId(1), RequestId(2), true)
            .await;
    assert!(
        result.listed,
        "ListProjects should contain the created project"
    );
    assert!(
        result.saw_project_saved,
        "expected ProjectSaved push after CreateProject"
    );
}

async fn connect_welcomed(token: &str) -> as_server::testing::WsStream {
    let bus = Arc::new(BroadcastEventBus::new(64));
    let url = serve(token, bus).await;
    let mut ws = connect(&url).await;
    send_client(&mut ws, &hello(token, PROTOCOL_VERSION)).await;
    expect_welcome(&mut ws).await;
    ws
}

#[tokio::test]
async fn unwired_command_returns_provider_unavailable() {
    let mut ws = connect_welcomed("secret").await;
    send_request(&mut ws, RequestId(9), Command::Doctor).await;
    match recv_server(&mut ws).await {
        ServerMessage::Response {
            outcome: as_protocol::Outcome::Failure { error },
            ..
        } => {
            assert_eq!(error.code, ErrorCode::ProviderUnavailable);
            assert!(error.message.contains("not wired"));
        }
        other => panic!("expected failure, got {other:?}"),
    }
}

#[tokio::test]
async fn hello_create_project_spawn_agent_reaches_idle() {
    let mut ws = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    assert_eq!(agent.name, "worker");
    assert_eq!(agent.status, AgentStatus::Idle);
}

#[tokio::test]
async fn set_permission_mode_returns_agent_and_pushes_saved() {
    let mut ws = connect_welcomed("secret").await;
    let git = make_git_dir();
    let path = git.path().to_string_lossy().into_owned();
    let agent = create_spawn_and_list_idle(&mut ws, path, sample_new_agent()).await;
    assert_eq!(agent.permission_mode, PermissionMode::Manual);
    let agent_id = agent.id.clone();
    send_request(
        &mut ws,
        RequestId(10),
        Command::SetPermissionMode {
            agent: agent_id.clone(),
            mode: PermissionMode::Auto,
        },
    )
    .await;
    let mut saw_saved = false;
    let mut updated = None;
    for _ in 0..20 {
        match recv_server(&mut ws).await {
            ServerMessage::Response {
                id,
                outcome:
                    as_protocol::Outcome::Success {
                        output: as_protocol::CommandOutput::Agent { agent: returned },
                    },
            } => {
                assert_eq!(id, RequestId(10));
                updated = Some(returned);
            }
            ServerMessage::Event {
                event: as_protocol::Event::AgentSaved { agent: saved },
            } if saved.id == agent_id && saved.permission_mode == PermissionMode::Auto => {
                saw_saved = true;
            }
            ServerMessage::Event { .. } => {}
            other => panic!("unexpected frame: {other:?}"),
        }
        if updated.is_some() && saw_saved {
            break;
        }
    }
    let updated = updated.expect("SetPermissionMode response");
    assert_eq!(updated.permission_mode, PermissionMode::Auto);
    assert!(saw_saved, "expected AgentSaved event with Auto mode");
}
