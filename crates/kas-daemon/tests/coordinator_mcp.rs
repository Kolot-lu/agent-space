//! `SendToCoordinator` starts the project coordinator and its real,
//! MCP-bearer-token-authenticated toolset separation from a worker's own token.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use axum::http::StatusCode;
use kas_protocol::{
    AgentEventKind, AgentId, AgentKind, AgentStatus, Command, CommandOutput, Event, Outcome,
    RequestId, ServerMessage,
};
use kas_server::testing::{expect_agent_response, recv_server, send_request};
use std::collections::VecDeque;

/// Lists agents and returns the project's coordinator.
async fn find_coordinator(
    ws: &mut kas_server::testing::WsStream,
    project: &kas_protocol::ProjectId,
    request_id: RequestId,
) -> kas_protocol::Agent {
    send_request(
        ws,
        request_id,
        Command::ListAgents {
            project: project.clone(),
        },
    )
    .await;
    loop {
        match recv_server(ws).await {
            ServerMessage::Response {
                id,
                outcome:
                    Outcome::Success {
                        output: CommandOutput::Agents { agents },
                    },
            } if id == request_id => {
                return agents
                    .into_iter()
                    .find(|agent| agent.kind == AgentKind::Coordinator)
                    .expect("coordinator agent listed");
            }
            ServerMessage::Response {
                outcome: Outcome::Failure { error },
                ..
            } => panic!("ListAgents failed: {error:?}"),
            ServerMessage::Event { .. } => {}
            other => panic!("expected ListAgents response, got {other:?}"),
        }
    }
}

/// True when `frames` already recorded the coordinator's bootstrap turn (it may have
/// finished before `ListAgents` runs; that is not a daemon bug).
fn saw_bootstrap_turn(frames: &VecDeque<ServerMessage>, coordinator: &AgentId) -> bool {
    frames.iter().any(|message| match message {
        ServerMessage::Event {
            event: Event::AgentSaved { agent },
        } if agent.id == *coordinator
            && matches!(agent.status, AgentStatus::Starting | AgentStatus::Running) =>
        {
            true
        }
        ServerMessage::Event {
            event: Event::AgentEventAppended { event },
        } if event.agent_id == *coordinator
            && matches!(
                event.kind,
                AgentEventKind::Started | AgentEventKind::TurnFinished { .. }
            ) =>
        {
            true
        }
        _ => false,
    })
}

/// `SendToCoordinator` over `/ui` starts the project coordinator through the
/// real composed daemon (real `AcpConnector` + scripted `fake-acp-agent`). Its fake session gets
/// the bootstrap prompt, then the user's text (via the mailbox once the bootstrap turn ends,
/// exactly like mailbox delivery to any live agent). Both bearer tokens used below come from what each fake provider
/// process actually received in its own `session/new` call (see `UpdateScript::EchoMcpToken`),
/// not from the daemon's token registry, so the test proves the real `LaunchSpec.mcp` wiring.
/// The coordinator's token really authenticates at `/mcp` as the coordinator toolset: a
/// coordinator-only tool succeeds for it, and a separately-spawned worker's own token is
/// refused for the same tool.
#[tokio::test]
async fn send_to_coordinator_starts_it_and_its_token_is_coordinator_only() {
    let token = "ui-token";
    let user_marker = "user-text-marker-32";
    let data = tempfile::tempdir().expect("data dir");
    let script_path = data.path().join("coordinator-script.json");
    common::write_coordinator_mcp_script(&script_path, user_marker);

    let (relay, mut ws) =
        common::connect_relay(data.path().to_path_buf(), token, script_path).await;

    let (_git, project_id) = common::create_project(&mut ws, "Demo").await;
    let mut backlog = VecDeque::new();

    let coord_token = common::send_and_capture_echo(
        &mut ws,
        RequestId(2),
        Command::SendToCoordinator {
            project: project_id.clone(),
            text: user_marker.into(),
            permission_mode: None,
        },
        None,
        &mut backlog,
    )
    .await;

    let coordinator = find_coordinator(&mut ws, &project_id, RequestId(3)).await;
    assert!(
        !coord_token.is_empty(),
        "bootstrap prompt must have been received: fake agent echoes the session MCP token"
    );
    assert!(
        matches!(coordinator.status, AgentStatus::Running | AgentStatus::Idle),
        "coordinator should exist after SendToCoordinator; bootstrap may already be Idle: {:?}",
        coordinator.status
    );
    assert!(
        saw_bootstrap_turn(&backlog, &coordinator.id),
        "SendToCoordinator must have started a bootstrap turn (AgentSaved or timeline event)"
    );

    send_request(
        &mut ws,
        RequestId(4),
        Command::SpawnAgent {
            project: project_id.clone(),
            agent: common::relay_agent("worker", AgentKind::Worker),
        },
    )
    .await;
    let worker = expect_agent_response(&mut ws, RequestId(4)).await;

    let worker_token = common::send_and_capture_echo(
        &mut ws,
        RequestId(5),
        Command::SendInput {
            agent: worker.id.clone(),
            text: "echo-mcp-token".into(),
        },
        Some(&worker.id),
        &mut backlog,
    )
    .await;

    let (status, ok) = common::call_tool(
        relay.mcp_router.clone(),
        &coord_token,
        "list_permission_requests",
        &serde_json::json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "coordinator token call: {ok}");
    assert!(
        ok.get("error").is_none(),
        "coordinator-only tool must succeed for the coordinator's own token: {ok}"
    );

    let (_status, refused) = common::call_tool(
        relay.mcp_router.clone(),
        &worker_token,
        "list_permission_requests",
        &serde_json::json!({}),
    )
    .await;
    let refused_text = refused.to_string().to_ascii_lowercase();
    assert!(
        refused_text.contains("coordinator") && refused_text.contains("toolset"),
        "a worker token must be refused the coordinator-only tool: {refused}"
    );

    // Mailbox delivers the queued user text as the next prompt after bootstrap ends.
    common::assert_marker_delivered(&mut ws, &coordinator, user_marker, &mut backlog).await;
}
