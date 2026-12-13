//! Permission, completion, and negative checks for the coordinator loop scenario.

use super::flow::FlowIds;
use super::lists::{list_pending_permissions, list_tasks};
use super::script::{AFTER_PERMISSION, PERMISSION_PROMPT};
use super::server::RelayServer;
use super::ui::{
    assert_marker_delivered, is_pending, request_output, send_input_done, wait_permission_saved,
};
use super::{call_tool, call_tool_ok};
use axum::http::StatusCode;
use kas_protocol::{
    Answerer, Command, PermissionStatus, ProjectId, RequestId, ServerMessage, TaskStatus,
};
use kas_server::testing::WsStream;
use std::collections::VecDeque;

pub(crate) async fn answer_worker_permission(
    relay: &RelayServer,
    ws: &mut WsStream,
    project_id: &ProjectId,
    coord_token: &str,
    ids: &FlowIds,
    req: &mut u32,
    backlog: &mut VecDeque<ServerMessage>,
) {
    *req += 1;
    send_input_done(
        ws,
        &ids.backend,
        PERMISSION_PROMPT,
        RequestId(*req),
        backlog,
    )
    .await;
    let pending = wait_permission_saved(ws, backlog, |request| {
        request.agent_id == ids.backend.id && is_pending(&request.status)
    })
    .await;
    *req += 1;
    let listed = list_pending_permissions(ws, project_id, RequestId(*req), backlog).await;
    assert!(
        listed.iter().any(|request| request.id == pending.id),
        "ListPendingPermissions should include the pending request"
    );
    let listed_mcp = call_tool_ok(
        relay.mcp_router.clone(),
        coord_token,
        "list_permission_requests",
        &serde_json::json!({}),
    )
    .await;
    assert!(
        listed_mcp.contains(pending.id.as_str()),
        "coordinator list_permission_requests: {listed_mcp}"
    );
    call_tool_ok(
        relay.mcp_router.clone(),
        coord_token,
        "answer_permission",
        &serde_json::json!({ "id": pending.id.as_str(), "choice": "allow" }),
    )
    .await;
    let answered = wait_permission_saved(ws, backlog, |request| {
        request.id == pending.id
            && matches!(
                request.status,
                PermissionStatus::Answered {
                    by: Answerer::Coordinator,
                    ..
                }
            )
    })
    .await;
    assert!(matches!(
        answered.status,
        PermissionStatus::Answered {
            option_id: ref option,
            by: Answerer::Coordinator,
        } if option == "allow"
    ));
    assert_marker_delivered(ws, &ids.backend, AFTER_PERMISSION, backlog).await;
}

pub(crate) async fn complete_and_assert_review(
    relay: &RelayServer,
    ws: &mut WsStream,
    project: &ProjectId,
    coord_token: &str,
    ids: &FlowIds,
    next_request: &mut u32,
    frames: &mut VecDeque<ServerMessage>,
) {
    for (token, summary) in [
        (&ids.backend_token, "backend done"),
        (&ids.frontend_token, "frontend done"),
    ] {
        call_tool_ok(
            relay.mcp_router.clone(),
            token,
            "complete_task",
            &serde_json::json!({ "summary": summary }),
        )
        .await;
    }
    *next_request += 1;
    let tasks = list_tasks(ws, project, RequestId(*next_request), frames).await;
    assert_eq!(tasks.len(), 2);
    assert!(
        tasks.iter().all(|task| task.status == TaskStatus::Review),
        "complete_task should leave tasks in review: {tasks:?}"
    );
    let inbox = call_tool_ok(
        relay.mcp_router.clone(),
        coord_token,
        "read_inbox",
        &serde_json::json!({}),
    )
    .await;
    assert!(
        inbox.contains("backend done") && inbox.contains("frontend done"),
        "coordinator inbox should carry completion notes: {inbox}"
    );
}

pub(crate) async fn assert_worker_negatives(
    relay: &RelayServer,
    ws: &mut WsStream,
    ids: &FlowIds,
    next_request: &mut u32,
    frames: &mut VecDeque<ServerMessage>,
) {
    let (_status, refused) = call_tool(
        relay.mcp_router.clone(),
        &ids.backend_token,
        "spawn_agent",
        &serde_json::json!({ "name": "x", "role": "core" }),
    )
    .await;
    let refused_text = refused.to_string().to_ascii_lowercase();
    assert!(
        refused_text.contains("coordinator") && refused_text.contains("toolset"),
        "worker must not use spawn_agent: {refused}"
    );
    *next_request += 1;
    let _ = request_output(
        ws,
        RequestId(*next_request),
        Command::StopAgent {
            agent: ids.backend.id.clone(),
        },
        frames,
    )
    .await;
    let (status, revoked) = call_tool(
        relay.mcp_router.clone(),
        &ids.backend_token,
        "whoami",
        &serde_json::json!({}),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "stopped agent token must be rejected: {revoked}"
    );
}
