//! Mailbox delivery into a live session once a turn finishes.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use axum::http::StatusCode;
use kas_mcp::{McpCaller, ToolsetKind};
use kas_protocol::{AgentKind, Command, CommandOutput, Outcome, RequestId, ServerMessage};
use kas_server::testing::{expect_agent_response, recv_server, send_request};
use std::str::FromStr;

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
                "updates": crate::common::ack_marker_updates(inbox_marker),
            },
        ],
    });
    crate::common::write_script(path, &script);
}

async fn await_done(ws: &mut kas_server::testing::WsStream, request_id: RequestId) {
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

/// Creates a project and spawns coordinator agent A and worker agent B in it. Keeps the
/// project's git dir alive (returned) so B's later worktree/session use stays valid.
async fn spawn_relay_agents(
    ws: &mut kas_server::testing::WsStream,
) -> (
    tempfile::TempDir,
    kas_protocol::ProjectId,
    kas_protocol::Agent,
    kas_protocol::Agent,
) {
    let (git, project_id) = crate::common::create_project(ws, "Demo").await;

    send_request(
        ws,
        RequestId(2),
        Command::SpawnAgent {
            project: project_id.clone(),
            agent: crate::common::relay_agent("coord", AgentKind::Coordinator),
        },
    )
    .await;
    let agent_a = expect_agent_response(ws, RequestId(2)).await;

    send_request(
        ws,
        RequestId(3),
        Command::SpawnAgent {
            project: project_id.clone(),
            agent: crate::common::relay_agent("worker", AgentKind::Worker),
        },
    )
    .await;
    let agent_b = expect_agent_response(ws, RequestId(3)).await;
    (git, project_id, agent_a, agent_b)
}

fn register_sender_token(
    mcp_tokens: &kas_mcp::TokenRegistry,
    project_id: &kas_protocol::ProjectId,
    agent_a: &kas_protocol::Agent,
) {
    mcp_tokens
        .insert(
            "tok-a",
            McpCaller {
                agent_id: kas_domain::AgentId::from_str(agent_a.id.as_str()).expect("agent a id"),
                project_id: kas_domain::ProjectId::from_str(project_id.as_str())
                    .expect("project id"),
                toolset: ToolsetKind::Coordinator,
            },
        )
        .expect("insert mcp token");
}

/// Sends `text` to `agent` and waits for the turn to start (`Running`), without waiting for it
/// to finish — the point is to catch the agent mid-turn before the mailbox message arrives.
async fn put_agent_mid_turn(
    ws: &mut kas_server::testing::WsStream,
    agent: &kas_protocol::Agent,
    text: &str,
) {
    send_request(
        ws,
        RequestId(4),
        Command::SendInput {
            agent: agent.id.clone(),
            text: text.into(),
            attachments: Vec::new(),
        },
    )
    .await;
    await_done(ws, RequestId(4)).await;
}

/// Calls MCP `send_message` as `tok-a`, addressed to `agent`, with `inbox_marker` as the
/// subject; asserts the call reports one message sent.
async fn send_inbox_message(router: axum::Router, agent: &kas_protocol::Agent, inbox_marker: &str) {
    let (status, sent) = crate::common::call_tool(
        router,
        "tok-a",
        "send_message",
        &serde_json::json!({
            "to": format!("agent:{}", agent.id.as_str()),
            "kind": "note",
            "subject": inbox_marker,
            "body": "please read this",
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "mcp call must succeed: {sent}");
    let text = crate::common::tool_text(&sent);
    assert!(
        text.contains("sent 1 message"),
        "send_message result: {text}"
    );
}

/// End-to-end mailbox relay: two agents spawned through the real composed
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

    let (relay, mut ws) =
        crate::common::connect_relay(data.path().to_path_buf(), token, script_path).await;

    let (_git, project_id, agent_a, agent_b) = spawn_relay_agents(&mut ws).await;
    register_sender_token(&relay.mcp_tokens, &project_id, &agent_a);

    // Put B mid-turn before A's message arrives: delivery must wait for `on_turn_finished`,
    // not the immediate-if-idle path on send.
    put_agent_mid_turn(&mut ws, &agent_b, start_marker).await;
    send_inbox_message(relay.mcp_router, &agent_b, inbox_marker).await;

    // B's turn ends ~300ms after SendInput; the mailbox then delivers the digest as B's next
    // prompt, and the fake agent echoes the inbox marker back as assistant text.
    crate::common::assert_marker_delivered(
        &mut ws,
        &agent_b,
        inbox_marker,
        &mut std::collections::VecDeque::new(),
    )
    .await;
}
