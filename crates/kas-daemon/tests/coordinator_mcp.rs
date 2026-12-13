//! `SendToCoordinator` starts the project coordinator and its real,
//! MCP-bearer-token-authenticated toolset separation from a worker's own token.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use axum::http::StatusCode;
use kas_protocol::{
    AgentKind, AgentStatus, Command, CommandOutput, Outcome, RequestId, ServerMessage,
};
use kas_server::testing::{expect_agent_response, recv_server, send_request};
use std::collections::VecDeque;

/// Writes a three-turn fake-agent script for the `SendToCoordinator` test: the first turn
/// matches the coordinator bootstrap prompt (a line from `prompts::COORDINATOR`), echoes back
/// the bearer token it received in `session/new` (see `UpdateScript::EchoMcpToken`), then
/// finishes; the second matches a dedicated probe prompt and echoes its own bearer token the
/// same way (used to fetch a freshly-spawned worker's token); the third matches the mailbox
/// digest once it carries `user_marker` and echoes it back as assistant text.
fn write_coordinator_script(path: &std::path::Path, user_marker: &str) {
    let script = serde_json::json!({
        "session_id": "fake-default",
        "turns": [
            {
                "on_prompt_contains": "You coordinate coding agents",
                "updates": [
                    {"type": "echo_mcp_token"},
                    {"type": "turn_finished", "stop_reason": "end_turn", "delay_ms": 50},
                ],
            },
            {
                "on_prompt_contains": "echo-mcp-token",
                "updates": [
                    {"type": "echo_mcp_token"},
                    {"type": "turn_finished", "stop_reason": "end_turn"},
                ],
            },
            {
                "on_prompt_contains": user_marker,
                "updates": common::ack_marker_updates(user_marker),
            },
        ],
    });
    common::write_script(path, &script);
}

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
    write_coordinator_script(&script_path, user_marker);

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
    assert_eq!(
        coordinator.status,
        AgentStatus::Running,
        "coordinator should be mid-bootstrap-turn right after SendToCoordinator"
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

    // The bootstrap turn finishes shortly after SendToCoordinator; the mailbox then delivers
    // the queued user text as the coordinator's next prompt, and the fake agent echoes it back.
    common::assert_marker_delivered(&mut ws, &coordinator, user_marker, &mut backlog).await;
}
