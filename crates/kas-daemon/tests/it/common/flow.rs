//! Scenario steps for the composed-daemon coordinator loop test (plan, spawn, relay).

use super::lists::{agent_named, list_agents};
use super::script::{BUSY_PROMPT, CONTRACT_MARKER, USER_TEXT};
use super::server::RelayServer;
use super::ui::{
    assert_marker_absent, assert_marker_delivered, send_and_capture_echo, send_input_done,
};
use super::{call_tool_ok, field_after};
use kas_protocol::{
    Agent, AgentKind, Command, Event, PermissionMode, ProjectId, RequestId, ServerMessage,
};
use kas_server::testing::WsStream;
use std::collections::VecDeque;
use std::time::Duration;

pub(crate) struct FlowIds {
    pub(crate) backend_task_id: String,
    pub(crate) frontend_task_id: String,
    pub(crate) backend: Agent,
    pub(crate) frontend: Agent,
    pub(crate) backend_token: String,
    pub(crate) frontend_token: String,
}

pub(crate) async fn start_coordinator(
    ws: &mut WsStream,
    project_id: &ProjectId,
    req: &mut u32,
    backlog: &mut VecDeque<ServerMessage>,
) -> (String, Agent) {
    *req += 1;
    let coord_token = send_and_capture_echo(
        ws,
        RequestId(*req),
        Command::SendToCoordinator {
            project: project_id.clone(),
            text: USER_TEXT.into(),
            permission_mode: None,
        },
        None,
        backlog,
    )
    .await;
    *req += 1;
    let agents = list_agents(ws, project_id, RequestId(*req), backlog).await;
    let coordinator = agents
        .iter()
        .find(|agent| agent.kind == AgentKind::Coordinator)
        .cloned()
        .expect("coordinator agent listed after SendToCoordinator");
    assert_eq!(coordinator.kind, AgentKind::Coordinator);
    assert_eq!(coordinator.permission_mode, PermissionMode::Manual);
    assert!(
        backlog.iter().any(|message| {
            matches!(
                message,
                ServerMessage::Event {
                    event: Event::AgentSaved { agent },
                } if agent.id == coordinator.id
                    && agent.kind == AgentKind::Coordinator
                    && agent.permission_mode == PermissionMode::Manual
            )
        }),
        "SendToCoordinator should push AgentSaved for a manual-mode coordinator"
    );
    (coord_token, coordinator)
}

pub(crate) async fn plan_spawn_and_capture_tokens(
    relay: &RelayServer,
    ws: &mut WsStream,
    project_id: &ProjectId,
    coord_token: &str,
    req: &mut u32,
    backlog: &mut VecDeque<ServerMessage>,
) -> FlowIds {
    let backend_task_id = field_after(
        &call_tool_ok(
            relay.mcp_router.clone(),
            coord_token,
            "create_task",
            &serde_json::json!({
                "title": "Backend work",
                "role": "backend",
                "description": "implement api",
            }),
        )
        .await,
        "id",
    );
    let frontend_task_id = field_after(
        &call_tool_ok(
            relay.mcp_router.clone(),
            coord_token,
            "create_task",
            &serde_json::json!({
                "title": "Frontend work",
                "role": "frontend",
                "description": "implement ui",
            }),
        )
        .await,
        "id",
    );
    let backend_id = field_after(&spawn_worker(relay, coord_token, "backend").await, "id");
    let frontend_id = field_after(&spawn_worker(relay, coord_token, "frontend").await, "id");
    call_tool_ok(
        relay.mcp_router.clone(),
        coord_token,
        "assign_task",
        &serde_json::json!({ "task": backend_task_id, "agent": backend_id }),
    )
    .await;
    call_tool_ok(
        relay.mcp_router.clone(),
        coord_token,
        "assign_task",
        &serde_json::json!({ "task": frontend_task_id, "agent": frontend_id }),
    )
    .await;
    *req += 1;
    let agents = list_agents(ws, project_id, RequestId(*req), backlog).await;
    let backend = agent_named(&agents, "backend");
    let frontend = agent_named(&agents, "frontend");
    *req += 1;
    let backend_token = send_and_capture_echo(
        ws,
        RequestId(*req),
        Command::SendInput {
            agent: backend.id.clone(),
            text: "echo-mcp-token".into(),
            attachments: Vec::new(),
        },
        Some(&backend.id),
        backlog,
    )
    .await;
    *req += 1;
    let frontend_token = send_and_capture_echo(
        ws,
        RequestId(*req),
        Command::SendInput {
            agent: frontend.id.clone(),
            text: "echo-mcp-token".into(),
            attachments: Vec::new(),
        },
        Some(&frontend.id),
        backlog,
    )
    .await;
    FlowIds {
        backend_task_id,
        frontend_task_id,
        backend,
        frontend,
        backend_token,
        frontend_token,
    }
}

async fn spawn_worker(relay: &RelayServer, coord_token: &str, name: &str) -> String {
    call_tool_ok(
        relay.mcp_router.clone(),
        coord_token,
        "spawn_agent",
        &serde_json::json!({
            "name": name,
            "role": name,
            "provider": "fake",
            "model": "fake-model",
            "permissions": "manual",
            "kind": "worker",
        }),
    )
    .await
}

pub(crate) async fn assert_workers_see_own_tasks(relay: &RelayServer, ids: &FlowIds) {
    let backend_mine = call_tool_ok(
        relay.mcp_router.clone(),
        &ids.backend_token,
        "get_my_task",
        &serde_json::json!({}),
    )
    .await;
    let frontend_mine = call_tool_ok(
        relay.mcp_router.clone(),
        &ids.frontend_token,
        "get_my_task",
        &serde_json::json!({}),
    )
    .await;
    assert!(
        backend_mine.contains(&ids.backend_task_id),
        "{backend_mine}"
    );
    assert!(
        frontend_mine.contains(&ids.frontend_task_id),
        "{frontend_mine}"
    );
}

pub(crate) async fn exchange_contract_while_busy(
    relay: &RelayServer,
    ws: &mut WsStream,
    ids: &FlowIds,
    req: &mut u32,
    backlog: &mut VecDeque<ServerMessage>,
) {
    *req += 1;
    send_input_done(ws, &ids.frontend, BUSY_PROMPT, RequestId(*req), backlog).await;
    call_tool_ok(
        relay.mcp_router.clone(),
        &ids.backend_token,
        "send_message",
        &serde_json::json!({
            "to": format!("agent:{}", ids.frontend.id.as_str()),
            "kind": "contract_changed",
            "subject": CONTRACT_MARKER,
            "body": "api shape changed",
        }),
    )
    .await;
    let queued = call_tool_ok(
        relay.mcp_router.clone(),
        &ids.frontend_token,
        "read_inbox",
        &serde_json::json!({ "unread_only": true }),
    )
    .await;
    assert!(
        queued.contains(CONTRACT_MARKER),
        "message should be queued while recipient is busy: {queued}"
    );
    assert_marker_absent(
        ws,
        &ids.frontend,
        CONTRACT_MARKER,
        backlog,
        Duration::from_millis(250),
    )
    .await;
    assert_marker_delivered(ws, &ids.frontend, CONTRACT_MARKER, backlog).await;
}
