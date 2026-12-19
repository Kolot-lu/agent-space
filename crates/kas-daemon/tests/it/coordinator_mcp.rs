//! `SendToCoordinator` starts the project coordinator and its real,
//! MCP-bearer-token-authenticated toolset separation from a worker's own token.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use axum::http::StatusCode;
use kas_protocol::{
    AgentEventKind, AgentId, AgentKind, AgentStatus, Command, CommandOutput, Event, RequestId,
    ServerMessage,
};
use std::collections::VecDeque;

/// Lists agents and returns the project's coordinator, parking events on `backlog`.
async fn find_coordinator(
    ws: &mut kas_server::testing::WsStream,
    project: &kas_protocol::ProjectId,
    request_id: RequestId,
    backlog: &mut VecDeque<ServerMessage>,
) -> kas_protocol::Agent {
    let output = crate::common::request_output(
        ws,
        request_id,
        Command::ListAgents {
            project: project.clone(),
        },
        backlog,
    )
    .await;
    match output {
        CommandOutput::Agents { agents } => agents
            .into_iter()
            .find(|agent| agent.kind == AgentKind::Coordinator)
            .expect("coordinator agent listed"),
        other => panic!("expected ListAgents response, got {other:?}"),
    }
}

fn assert_user_message_once(frames: &VecDeque<ServerMessage>, agent: &AgentId, text: &str) {
    let count = frames
        .iter()
        .filter(|message| match message {
            ServerMessage::Event {
                event: Event::AgentEventAppended { event },
            } if event.agent_id == *agent => {
                matches!(
                    &event.kind,
                    AgentEventKind::UserMessage { text: body, .. } if body == text
                )
            }
            _ => false,
        })
        .count();
    assert_eq!(
        count, 1,
        "SendToCoordinator must broadcast UserMessage exactly once"
    );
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
/// one first prompt with bootstrap plus the user's text. Both bearer tokens used below come from
/// what each fake provider process actually received in its own `session/new` call (see
/// `UpdateScript::EchoMcpToken`), not from the daemon's token registry, so the test proves the
/// real `LaunchSpec.mcp` wiring. The coordinator's token really authenticates at `/mcp` as the
/// coordinator toolset: a coordinator-only tool succeeds for it, and a separately-spawned
/// worker's own token is refused for the same tool.
#[tokio::test]
async fn send_to_coordinator_starts_it_and_its_token_is_coordinator_only() {
    let token = "ui-token";
    let user_marker = "user-text-marker-32";
    let data = tempfile::tempdir().expect("data dir");
    let script_path = data.path().join("coordinator-script.json");
    crate::common::write_coordinator_mcp_script(&script_path, user_marker);

    let (relay, mut ws) =
        crate::common::connect_relay(data.path().to_path_buf(), token, script_path).await;

    let (_git, project_id) = crate::common::create_project(&mut ws, "Demo").await;
    let mut backlog = VecDeque::new();

    let coord_token = crate::common::send_and_capture_echo(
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

    let coordinator = find_coordinator(&mut ws, &project_id, RequestId(3), &mut backlog).await;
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
    assert_user_message_once(&backlog, &coordinator.id, user_marker);

    let worker = match crate::common::request_output(
        &mut ws,
        RequestId(4),
        Command::SpawnAgent {
            project: project_id.clone(),
            agent: crate::common::relay_agent("worker", AgentKind::Worker),
        },
        &mut backlog,
    )
    .await
    {
        CommandOutput::Agent { agent } => agent,
        other => panic!("expected SpawnAgent response, got {other:?}"),
    };

    let worker_token = crate::common::send_and_capture_echo(
        &mut ws,
        RequestId(5),
        Command::SendInput {
            agent: worker.id.clone(),
            text: "echo-mcp-token".into(),
            attachments: Vec::new(),
        },
        Some(&worker.id),
        &mut backlog,
    )
    .await;

    let (status, ok) = crate::common::call_tool(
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

    let (_status, refused) = crate::common::call_tool(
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

    // First prompt includes the user text; the script acks the marker on that same turn.
    crate::common::assert_marker_delivered(&mut ws, &coordinator, user_marker, &mut backlog).await;
}
