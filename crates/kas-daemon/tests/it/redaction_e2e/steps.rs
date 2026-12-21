//! Task, memory and command steps for the redaction e2e.

use super::{MASK, Ui, VALUE};
use kas_protocol::{Command, MemoryKind, RequestId};
use std::time::Duration;

pub(super) async fn assign_and_echo(
    relay: &crate::common::RelayServer,
    ui: &mut Ui<'_>,
    coord_token: &str,
    worker: &kas_protocol::Agent,
) {
    let created = crate::common::call_tool_ok(
        relay.mcp_router.clone(),
        coord_token,
        "create_task",
        &serde_json::json!({ "title": "Ship", "role": "core" }),
    )
    .await;
    ui.seen.push(created.clone());
    let task = crate::common::field_after(&created, "id");
    crate::common::call_tool_ok(
        relay.mcp_router.clone(),
        coord_token,
        "assign_task",
        &serde_json::json!({ "task": task, "agent": worker.id.to_string() }),
    )
    .await;
    crate::common::call_tool_ok(
        relay.mcp_router.clone(),
        coord_token,
        "update_task",
        &serde_json::json!({ "task": task, "command": "start" }),
    )
    .await;
    *ui.req += 1;
    crate::common::send_input_done(ui.ws, worker, "leak-now", RequestId(*ui.req), ui.backlog).await;
    wait_masked_events(ui, worker).await;
}

async fn wait_masked_events(ui: &mut Ui<'_>, worker: &kas_protocol::Agent) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    let mut assistant = false;
    let mut tool = false;
    while tokio::time::Instant::now() < deadline && !(assistant && tool) {
        let Some(message) =
            kas_server::testing::recv_server_timeout(ui.ws, Duration::from_millis(500)).await
        else {
            continue;
        };
        let json = serde_json::to_string(&message).expect("frame");
        ui.seen.push(json);
        if let kas_protocol::ServerMessage::Event {
            event: kas_protocol::Event::AgentEventAppended { event },
        } = message
            && event.agent_id == worker.id
        {
            match event.kind {
                kas_protocol::AgentEventKind::AssistantText { text } if text.contains(MASK) => {
                    assistant = true;
                }
                kas_protocol::AgentEventKind::ToolResult {
                    output: Some(text), ..
                } if text.contains(MASK) => {
                    tool = true;
                }
                _ => {}
            }
        }
    }
    assert!(assistant && tool, "masked assistant and tool result");
}

pub(super) async fn finish_work(
    relay: &crate::common::RelayServer,
    ui: &mut Ui<'_>,
    root: &std::path::Path,
    worker_token: &str,
) {
    let done = crate::common::call_tool_ok(
        relay.mcp_router.clone(),
        worker_token,
        "complete_task",
        &serde_json::json!({ "summary": format!("finished {VALUE}") }),
    )
    .await;
    ui.seen.push(done);
    *ui.req += 1;
    let reports = crate::common::request_output_seen(
        ui.ws,
        RequestId(*ui.req),
        Command::ListReports {
            project: ui.project.clone(),
            task: None,
            limit: Some(10),
        },
        ui.backlog,
        ui.seen,
    )
    .await;
    ui.seen
        .push(serde_json::to_string(&reports).expect("reports"));
    remember_and_command(relay, ui, root, worker_token).await;
}

async fn remember_and_command(
    relay: &crate::common::RelayServer,
    ui: &mut Ui<'_>,
    root: &std::path::Path,
    worker_token: &str,
) {
    *ui.req += 1;
    let memory = crate::common::request_output_seen(
        ui.ws,
        RequestId(*ui.req),
        Command::RememberMemoryRecord {
            project_id: ui.project.clone(),
            kind: MemoryKind::Fact,
            title: format!("note {VALUE}"),
            body: format!("body {VALUE}"),
            tags: vec!["note".into()],
        },
        ui.backlog,
        ui.seen,
    )
    .await;
    ui.seen
        .push(serde_json::to_string(&memory).expect("memory"));
    let printed = relay_print(relay, worker_token, root).await;
    ui.seen.push(printed);
    *ui.req += 1;
    let feed = crate::common::request_output_seen(
        ui.ws,
        RequestId(*ui.req),
        Command::ListFeed {
            project: ui.project.clone(),
            before: None,
            limit: Some(20),
        },
        ui.backlog,
        ui.seen,
    )
    .await;
    ui.seen.push(serde_json::to_string(&feed).expect("feed"));
}

async fn relay_print(
    relay: &crate::common::RelayServer,
    worker_token: &str,
    root: &std::path::Path,
) -> String {
    std::fs::write(root.join("note.txt"), VALUE).expect("write");
    let ran = crate::common::call_tool_ok(
        relay.mcp_router.clone(),
        worker_token,
        "run_command",
        &serde_json::json!({
            "argv": ["cat", "note.txt"],
            "class": "other",
            "wait": "detached",
        }),
    )
    .await;
    let id = crate::common::field_after(&ran, "id");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let output = crate::common::call_tool_ok(
            relay.mcp_router.clone(),
            worker_token,
            "command_output",
            &serde_json::json!({ "id": id }),
        )
        .await;
        if output.contains(MASK) || tokio::time::Instant::now() >= deadline {
            assert!(output.contains(MASK), "{output}");
            assert!(!output.contains(VALUE), "{output}");
            return output;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
