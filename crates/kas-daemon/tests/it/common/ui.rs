//! `/ui` request and event helpers for `kas-daemon` integration tests.

use kas_protocol::{
    Agent, AgentEventKind, Command, CommandOutput, Event, Outcome, PermissionRequest,
    PermissionStatus, RequestId, ServerMessage,
};
use kas_server::testing::{recv_server_timeout, send_request};
use std::collections::VecDeque;
use std::time::Duration;

/// Upper bound for one agent round trip: spawning the fake agent is slow on CI runners
/// (Windows especially); waits return as soon as the frame arrives.
const AGENT_ROUND_TRIP: Duration = Duration::from_secs(20);

enum FrameHit<T> {
    Found(T),
    Keep(Box<ServerMessage>),
}

fn remember_frame(seen: &mut Option<&mut Vec<String>>, message: &ServerMessage) {
    if let Some(seen) = seen.as_mut() {
        seen.push(serde_json::to_string(message).expect("encode frame"));
    }
}

/// Drains `backlog` then the socket until `classify` returns [`FrameHit::Found`].
async fn wait_frame<T>(
    ws: &mut kas_server::testing::WsStream,
    backlog: &mut VecDeque<ServerMessage>,
    mut classify: impl FnMut(ServerMessage) -> FrameHit<T>,
    what: &str,
    mut seen: Option<&mut Vec<String>>,
) -> T {
    let mut kept = VecDeque::new();
    while let Some(message) = backlog.pop_front() {
        match classify(message) {
            FrameHit::Found(value) => {
                backlog.append(&mut kept);
                return value;
            }
            FrameHit::Keep(message) => kept.push_back(*message),
        }
    }
    *backlog = kept;
    let deadline = tokio::time::Instant::now() + AGENT_ROUND_TRIP;
    while tokio::time::Instant::now() < deadline {
        let Some(message) = recv_server_timeout(ws, Duration::from_millis(500)).await else {
            continue;
        };
        remember_frame(&mut seen, &message);
        match classify(message) {
            FrameHit::Found(value) => return value,
            FrameHit::Keep(message) => backlog.push_back(*message),
        }
    }
    panic!("timed out waiting for {what}");
}

/// Asks `agent` to echo its MCP token and returns that echo.
pub(crate) async fn echo_mcp_token(
    ws: &mut kas_server::testing::WsStream,
    request_id: RequestId,
    agent: &kas_protocol::AgentId,
    backlog: &mut VecDeque<ServerMessage>,
) -> String {
    send_and_capture_echo(
        ws,
        request_id,
        Command::SendInput {
            agent: agent.clone(),
            text: "echo-mcp-token".into(),
            attachments: Vec::new(),
        },
        Some(agent),
        backlog,
    )
    .await
}

/// Sends `command`, waiting for `Done` while capturing the first matching `AssistantText`.
///
/// Unrelated frames go onto `backlog`. `expect_agent` is `None` only for a bootstrap turn
/// where the sole live agent is the one being created.
pub(crate) async fn send_and_capture_echo(
    ws: &mut kas_server::testing::WsStream,
    request_id: RequestId,
    command: Command,
    expect_agent: Option<&kas_protocol::AgentId>,
    backlog: &mut VecDeque<ServerMessage>,
) -> String {
    send_request(ws, request_id, command).await;
    let mut done = false;
    let mut echoed = None;
    let deadline = tokio::time::Instant::now() + AGENT_ROUND_TRIP;
    while (!done || echoed.is_none()) && tokio::time::Instant::now() < deadline {
        let Some(message) = recv_server_timeout(ws, Duration::from_millis(500)).await else {
            continue;
        };
        match message {
            ServerMessage::Response {
                id,
                outcome:
                    Outcome::Success {
                        output: CommandOutput::Done | CommandOutput::PromptDelivery { .. },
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

/// Polls until `agent` echoes `inbox_marker` as assistant text (checking `backlog` first).
pub(crate) async fn assert_marker_delivered(
    ws: &mut kas_server::testing::WsStream,
    agent: &Agent,
    inbox_marker: &str,
    backlog: &mut VecDeque<ServerMessage>,
) {
    let deadline = tokio::time::Instant::now() + AGENT_ROUND_TRIP;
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
        if assistant_marker_hit(&message, agent, inbox_marker) {
            delivered = true;
        }
    }
    assert!(
        delivered,
        "agent's live session should echo the marker (first prompt or mailbox digest)"
    );
}

/// Waits for a UI response matching `request_id`, parking unrelated frames on `backlog`.
pub(crate) async fn await_response(
    ws: &mut kas_server::testing::WsStream,
    request_id: RequestId,
    backlog: &mut VecDeque<ServerMessage>,
) -> CommandOutput {
    await_response_inner(ws, request_id, backlog, None).await
}

/// Like [`await_response`], recording every socket frame JSON onto `seen`.
pub(crate) async fn await_response_seen(
    ws: &mut kas_server::testing::WsStream,
    request_id: RequestId,
    backlog: &mut VecDeque<ServerMessage>,
    seen: &mut Vec<String>,
) -> CommandOutput {
    await_response_inner(ws, request_id, backlog, Some(seen)).await
}

async fn await_response_inner(
    ws: &mut kas_server::testing::WsStream,
    request_id: RequestId,
    backlog: &mut VecDeque<ServerMessage>,
    seen: Option<&mut Vec<String>>,
) -> CommandOutput {
    wait_frame(
        ws,
        backlog,
        |message| match message {
            ServerMessage::Response {
                id,
                outcome: Outcome::Success { output },
            } if id == request_id => FrameHit::Found(output),
            ServerMessage::Response {
                id,
                outcome: Outcome::Failure { error },
            } if id == request_id => panic!("request {request_id:?} failed: {error:?}"),
            other => FrameHit::Keep(Box::new(other)),
        },
        &format!("response {request_id:?}"),
        seen,
    )
    .await
}

/// Sends `command` and returns its successful [`CommandOutput`].
pub(crate) async fn request_output(
    ws: &mut kas_server::testing::WsStream,
    request_id: RequestId,
    command: Command,
    backlog: &mut VecDeque<ServerMessage>,
) -> CommandOutput {
    send_request(ws, request_id, command).await;
    await_response(ws, request_id, backlog).await
}

/// Like [`request_output`], recording every socket frame JSON onto `seen`.
pub(crate) async fn request_output_seen(
    ws: &mut kas_server::testing::WsStream,
    request_id: RequestId,
    command: Command,
    backlog: &mut VecDeque<ServerMessage>,
    seen: &mut Vec<String>,
) -> CommandOutput {
    send_request(ws, request_id, command).await;
    await_response_seen(ws, request_id, backlog, seen).await
}

/// Waits until a `PermissionSaved` event matches `pred`.
pub(crate) async fn wait_permission_saved(
    ws: &mut kas_server::testing::WsStream,
    backlog: &mut VecDeque<ServerMessage>,
    mut pred: impl FnMut(&PermissionRequest) -> bool,
) -> PermissionRequest {
    wait_frame(
        ws,
        backlog,
        |message| match message {
            ServerMessage::Event {
                event: Event::PermissionSaved { request },
            } if pred(&request) => FrameHit::Found(request),
            other => FrameHit::Keep(Box::new(other)),
        },
        "PermissionSaved",
        None,
    )
    .await
}

fn assistant_marker_hit(message: &ServerMessage, agent: &Agent, marker: &str) -> bool {
    matches!(
        message,
        ServerMessage::Event {
            event: Event::AgentEventAppended { event },
        } if event.agent_id == agent.id
            && matches!(
                &event.kind,
                AgentEventKind::AssistantText { text } if text.contains(marker)
            )
    )
}

/// Asserts `agent` has not echoed `marker` within `window` (keeps non-matching frames).
pub(crate) async fn assert_marker_absent(
    ws: &mut kas_server::testing::WsStream,
    agent: &Agent,
    marker: &str,
    backlog: &mut VecDeque<ServerMessage>,
    window: Duration,
) {
    if backlog
        .iter()
        .any(|message| assistant_marker_hit(message, agent, marker))
    {
        panic!("marker {marker:?} delivered while agent should still be mid-turn");
    }
    let deadline = tokio::time::Instant::now() + window;
    while tokio::time::Instant::now() < deadline {
        let Some(message) = recv_server_timeout(ws, Duration::from_millis(100)).await else {
            continue;
        };
        assert!(
            !assistant_marker_hit(&message, agent, marker),
            "marker {marker:?} delivered while agent should still be mid-turn"
        );
        backlog.push_back(message);
    }
}

pub(crate) fn is_pending(status: &PermissionStatus) -> bool {
    matches!(status, PermissionStatus::Pending)
}

/// Waits until the timeline of `agent` says its turn ended as cancelled.
pub(crate) async fn wait_turn_cancelled(
    ws: &mut kas_server::testing::WsStream,
    backlog: &mut VecDeque<ServerMessage>,
    agent: &Agent,
) {
    wait_frame(
        ws,
        backlog,
        |message| match message {
            ServerMessage::Event {
                event: Event::AgentEventAppended { event },
            } if event.agent_id == agent.id
                && matches!(
                    event.kind,
                    AgentEventKind::TurnFinished {
                        stop_reason: kas_protocol::StopReason::Cancelled
                    }
                ) =>
            {
                FrameHit::Found(())
            }
            other => FrameHit::Keep(Box::new(other)),
        },
        "a cancelled TurnFinished",
        None,
    )
    .await;
}

/// Sends `SendInput` to `agent` and waits for the command `Done` (not turn end).
pub(crate) async fn send_input_done(
    ws: &mut kas_server::testing::WsStream,
    agent: &Agent,
    text: &str,
    request_id: RequestId,
    backlog: &mut VecDeque<ServerMessage>,
) {
    let _ = request_output(
        ws,
        request_id,
        Command::SendInput {
            agent: agent.id.clone(),
            text: text.into(),
            attachments: Vec::new(),
        },
        backlog,
    )
    .await;
}
