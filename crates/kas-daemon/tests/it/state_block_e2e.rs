//! A live compaction reaches the agent as one state block on its next input.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_protocol::{AgentKind, Command, RequestId};
use kas_server::testing::{expect_agent_response, send_request};
use serde_json::json;

const START: &str = "start-compaction-turn";
const BLOCK: &str = "Continue from this state";

/// Turn one compacts mid-turn, then finishes; turn two answers the state block.
fn write_script(path: &std::path::Path) {
    let script = json!({
        "session_id": "fake-default",
        "turns": [
            {
                "on_prompt_contains": START,
                "updates": [
                    {"type": "compaction", "status": "completed"},
                    {"type": "turn_finished", "stop_reason": "end_turn", "delay_ms": 300},
                ],
            },
            {
                "on_prompt_contains": BLOCK,
                "updates": crate::common::ack_marker_updates(BLOCK),
            },
        ],
    });
    crate::common::write_script(path, &script);
}

#[tokio::test]
async fn completed_compaction_delivers_the_state_block_as_next_input() {
    let data = tempfile::tempdir().expect("data dir");
    let script_path = data.path().join("state-script.json");
    write_script(&script_path);
    let (relay, mut ws) =
        crate::common::connect_relay(data.path().to_path_buf(), "ui-token", script_path).await;
    let (_git, project_id) = crate::common::create_project(&mut ws, "Demo").await;
    let mut agents = Vec::new();
    for (id, name, kind) in [
        (2, "coord", AgentKind::Coordinator),
        (3, "worker", AgentKind::Worker),
    ] {
        send_request(
            &mut ws,
            RequestId(id),
            Command::SpawnAgent {
                project: project_id.clone(),
                agent: crate::common::relay_agent(name, kind),
            },
        )
        .await;
        agents.push(expect_agent_response(&mut ws, RequestId(id)).await);
    }
    let (coord, worker) = (&agents[0], &agents[1]);
    crate::common::insert_coordinator_token(&relay, "tok-c", &project_id, coord.id.as_str());
    create_started_task(&relay, worker.id.as_str()).await;
    send_request(
        &mut ws,
        RequestId(4),
        Command::SendInput {
            agent: worker.id.clone(),
            text: START.into(),
            attachments: Vec::new(),
        },
    )
    .await;
    crate::common::assert_marker_delivered(
        &mut ws,
        worker,
        BLOCK,
        &mut std::collections::VecDeque::new(),
    )
    .await;
}

async fn create_started_task(relay: &crate::common::RelayServer, worker: &str) {
    let call = |tool: &'static str, args: serde_json::Value| {
        let router = relay.mcp_router.clone();
        async move { crate::common::call_tool_ok(router, "tok-c", tool, &args).await }
    };
    let created = call("create_task", json!({ "title": "Ship it", "role": "core" })).await;
    let task = crate::common::field_after(&created, "id");
    call("assign_task", json!({ "task": task, "agent": worker })).await;
    call("update_task", json!({ "task": task, "command": "start" })).await;
}
