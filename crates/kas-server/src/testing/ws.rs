//! Thin WebSocket client helpers for `/ui` protocol smoke tests.

use futures_util::{SinkExt, StreamExt};
use kas_protocol::{
    Agent, AgentId, AgentStatus, ClientMessage, Command, CommandOutput, Event, NewAgent, Outcome,
    PROTOCOL_VERSION, RequestId, ServerMessage,
};
use std::time::Duration;
use tokio_tungstenite::{connect_async, tungstenite::Message};

/// Open UI WebSocket stream type used by integration tests.
pub type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// Connects to a `ws://…/ui` URL.
pub async fn connect(url: &str) -> WsStream {
    let (ws, _) = connect_async(url).await.expect("connect");
    ws
}

/// Sends one encoded [`ClientMessage`].
pub async fn send_client(ws: &mut WsStream, message: &ClientMessage) {
    let payload = serde_json::to_string(message).expect("encode");
    ws.send(Message::Text(payload.into())).await.expect("send");
}

/// Sends a request command with the given id.
pub async fn send_request(ws: &mut WsStream, id: RequestId, command: Command) {
    send_client(ws, &ClientMessage::Request { id, command }).await;
}

/// Reads the next decoded [`ServerMessage`], answering pings.
pub async fn recv_server(ws: &mut WsStream) -> ServerMessage {
    loop {
        let msg = ws.next().await.expect("eof").expect("ws");
        match msg {
            Message::Text(text) => {
                return serde_json::from_str(&text).expect("decode server");
            }
            Message::Ping(payload) => {
                ws.send(Message::Pong(payload)).await.expect("pong");
            }
            Message::Close(_) => panic!("unexpected close"),
            _ => {}
        }
    }
}

/// Like [`recv_server`], but returns `None` when `timeout` elapses.
pub async fn recv_server_timeout(ws: &mut WsStream, timeout: Duration) -> Option<ServerMessage> {
    tokio::time::timeout(timeout, recv_server(ws)).await.ok()
}

/// Asserts the next frame is a Welcome at the current protocol version.
pub async fn expect_welcome(ws: &mut WsStream) {
    match recv_server(ws).await {
        ServerMessage::Welcome {
            protocol_version, ..
        } => {
            assert_eq!(protocol_version, PROTOCOL_VERSION);
        }
        other => panic!("expected welcome, got {other:?}"),
    }
}

/// Default worker spawn payload used by UI WebSocket tests (`worker` / `core` / Claude opus).
#[must_use]
pub fn sample_new_agent() -> NewAgent {
    NewAgent {
        name: "worker".into(),
        role: "core".into(),
        kind: kas_protocol::AgentKind::Worker,
        model: kas_protocol::ModelChoice {
            provider: "claude".into(),
            model: "opus".into(),
            reasoning_effort: None,
        },
        permission_mode: kas_protocol::PermissionMode::Manual,
        task: None,
    }
}

/// Builds a hello frame for the given UI token.
#[must_use]
pub fn hello_message(token: &str, client: &str) -> ClientMessage {
    ClientMessage::Hello {
        protocol_version: PROTOCOL_VERSION,
        token: token.to_owned(),
        client: client.into(),
    }
}

/// Waits for a response matching `request_id`, skipping push events.
pub async fn expect_success(ws: &mut WsStream, request_id: RequestId) -> Outcome {
    loop {
        match recv_server(ws).await {
            ServerMessage::Response { id, outcome } if id == request_id => return outcome,
            ServerMessage::Event { .. } => {}
            other => panic!("unexpected frame while waiting for {request_id:?}: {other:?}"),
        }
    }
}

/// Sends `command` as request `id` and returns its outcome (success or failure).
pub async fn request_outcome(ws: &mut WsStream, id: u32, command: Command) -> Outcome {
    send_request(ws, RequestId(id), command).await;
    expect_success(ws, RequestId(id)).await
}

/// Waits for a successful CreateProject (or Project) response for `request_id`.
pub async fn expect_project_response(
    ws: &mut WsStream,
    request_id: RequestId,
) -> kas_protocol::ProjectId {
    loop {
        match recv_server(ws).await {
            ServerMessage::Response {
                id,
                outcome:
                    Outcome::Success {
                        output: CommandOutput::Project { project },
                    },
            } => {
                assert_eq!(id, request_id);
                return project.id;
            }
            ServerMessage::Event { .. } => {}
            other => panic!("expected CreateProject success, got {other:?}"),
        }
    }
}

/// Waits for a successful SpawnAgent response for `request_id`.
pub async fn expect_agent_response(
    ws: &mut WsStream,
    request_id: RequestId,
) -> kas_protocol::Agent {
    loop {
        match recv_server(ws).await {
            ServerMessage::Response {
                id,
                outcome:
                    Outcome::Success {
                        output: CommandOutput::Agent { agent },
                    },
            } => {
                assert_eq!(id, request_id);
                return agent;
            }
            ServerMessage::Response {
                outcome: Outcome::Failure { error },
                ..
            } => panic!("SpawnAgent failed: {error:?}"),
            ServerMessage::Event { .. } => {}
            other => panic!("expected SpawnAgent success, got {other:?}"),
        }
    }
}

/// Waits until ListAgents reports `agent_id` as Idle.
pub async fn expect_agents_list_contains(
    ws: &mut WsStream,
    request_id: RequestId,
    agent_id: &AgentId,
) {
    loop {
        match recv_server(ws).await {
            ServerMessage::Response {
                id,
                outcome:
                    Outcome::Success {
                        output: CommandOutput::Agents { agents },
                    },
            } => {
                assert_eq!(id, request_id);
                assert!(
                    agents
                        .iter()
                        .any(|listed| listed.id == *agent_id && listed.status == AgentStatus::Idle)
                );
                return;
            }
            ServerMessage::Event { .. } => {}
            other => panic!("expected ListAgents success, got {other:?}"),
        }
    }
}

/// Result of [`create_project_and_await_list`].
#[derive(Debug, Clone, Copy)]
pub struct CreateListResult {
    /// Whether `ListProjects` contained `name`.
    pub listed: bool,
    /// Whether a matching `ProjectSaved` push was observed.
    pub saw_project_saved: bool,
}

/// Sends `CreateProject` and polls until `ListProjects` contains `name`.
///
/// When `require_saved` is true, also waits for a matching `ProjectSaved` push.
pub async fn create_project_and_await_list(
    ws: &mut WsStream,
    name: &str,
    path: String,
    create_id: RequestId,
    list_id: RequestId,
    require_saved: bool,
) -> CreateListResult {
    send_request(
        ws,
        create_id,
        Command::CreateProject {
            name: name.to_owned(),
            path,
            description: None,
            icon: None,
        },
    )
    .await;
    let mut listed = false;
    let mut saw_project_saved = false;
    // Generous: creating a project scans the folder, which is slow on shared CI runners.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !(listed && (!require_saved || saw_project_saved)) {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let Some(message) = recv_server_timeout(ws, remaining).await else {
            break;
        };
        match message {
            ServerMessage::Response { id, outcome } => match outcome {
                Outcome::Success {
                    output: CommandOutput::Project { project },
                } => {
                    assert_eq!(id, create_id);
                    assert_eq!(project.name, name);
                    send_request(ws, list_id, Command::ListProjects).await;
                }
                Outcome::Success {
                    output: CommandOutput::Projects { projects },
                } => {
                    assert_eq!(id, list_id);
                    listed = projects.iter().any(|project| project.name == name);
                }
                other => panic!("unexpected outcome {other:?}"),
            },
            ServerMessage::Event {
                event: Event::ProjectSaved { project },
            } if project.name == name => {
                saw_project_saved = true;
            }
            ServerMessage::Event { .. } => {}
            other => panic!("unexpected frame {other:?}"),
        }
    }
    CreateListResult {
        listed,
        saw_project_saved,
    }
}

/// Creates a project, spawns `agent`, and asserts ListAgents contains it Idle.
pub async fn create_spawn_and_list_idle(
    ws: &mut WsStream,
    project_path: String,
    agent: NewAgent,
) -> Agent {
    send_request(
        ws,
        RequestId(1),
        Command::CreateProject {
            name: "Demo".into(),
            path: project_path,
            description: None,
            icon: None,
        },
    )
    .await;
    let project_id = expect_project_response(ws, RequestId(1)).await;
    send_request(
        ws,
        RequestId(2),
        Command::SpawnAgent {
            project: project_id.clone(),
            agent,
        },
    )
    .await;
    let spawned = expect_agent_response(ws, RequestId(2)).await;
    send_request(
        ws,
        RequestId(3),
        Command::ListAgents {
            project: project_id,
            include_removed: false,
        },
    )
    .await;
    expect_agents_list_contains(ws, RequestId(3), &spawned.id).await;
    spawned
}
