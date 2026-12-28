//! Stopping an agent while it asks for a permission, over a real fake-agent session.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_protocol::{AgentKind, Command, PermissionStatus, RequestId};
use kas_server::testing::{expect_agent_response, send_request};
use std::collections::VecDeque;

const PROMPT: &str = "edit-that-needs-a-permission";

#[tokio::test]
async fn pausing_an_agent_that_asks_ends_the_turn_and_closes_the_request() {
    let data = tempfile::tempdir().expect("data dir");
    let script_path = data.path().join("pause-permission.json");
    let marker = "went-on-after-the-pause";
    crate::common::write_script(
        &script_path,
        &serde_json::json!({
            "session_id": "fake-default",
            "turns": [
                {
                    "on_prompt_contains": PROMPT,
                    "permission": {
                        "tool_title": "Edit",
                        "description": "Write file",
                        "options": [{"id": "allow", "label": "Allow", "kind": "allow_once"}],
                    },
                    "after_permission": [],
                },
                {
                    "on_prompt_contains": "You were paused",
                    "updates": crate::common::ack_marker_updates(marker),
                },
            ],
        }),
    );
    let (_relay, mut ws) =
        crate::common::connect_relay(data.path().to_path_buf(), "ui-token", script_path).await;
    let (_git, project) = crate::common::create_project(&mut ws, "Demo").await;
    send_request(
        &mut ws,
        RequestId(2),
        Command::SpawnAgent {
            project,
            agent: crate::common::relay_agent("worker", AgentKind::Worker),
        },
    )
    .await;
    let agent = expect_agent_response(&mut ws, RequestId(2)).await;
    let mut backlog = VecDeque::new();
    crate::common::send_input_done(&mut ws, &agent, PROMPT, RequestId(3), &mut backlog).await;
    let asked = crate::common::wait_permission_saved(&mut ws, &mut backlog, |request| {
        crate::common::is_pending(&request.status)
    })
    .await;

    let pause = Command::PauseAgent {
        agent: agent.id.clone(),
    };
    let _ = crate::common::request_output(&mut ws, RequestId(4), pause, &mut backlog).await;
    let closed = crate::common::wait_permission_saved(&mut ws, &mut backlog, |request| {
        request.id == asked.id && !crate::common::is_pending(&request.status)
    })
    .await;
    assert_eq!(closed.status, PermissionStatus::Cancelled);
    crate::common::wait_turn_cancelled(&mut ws, &mut backlog, &agent).await;

    let resume = Command::ResumeAgent {
        agent: agent.id.clone(),
    };
    let _ = crate::common::request_output(&mut ws, RequestId(5), resume, &mut backlog).await;
    crate::common::assert_marker_delivered(&mut ws, &agent, marker, &mut backlog).await;
}
