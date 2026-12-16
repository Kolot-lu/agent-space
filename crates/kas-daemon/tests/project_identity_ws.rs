//! MCP `update_project` must push identity events to connected `/ui` clients.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use axum::http::StatusCode;
use kas_domain::{AgentId, ProjectId};
use kas_mcp::{McpCaller, ToolsetKind};
use kas_protocol::{Event, ServerMessage};
use serde_json::json;
use std::str::FromStr;
use std::time::Duration;

#[tokio::test]
async fn mcp_update_project_broadcasts_saved_and_coordinator_identity() {
    let data = tempfile::tempdir().expect("data dir");
    let script = data.path().join("script.json");
    std::fs::write(&script, r#"{"session_id":"fake","turns":[]}"#).expect("script");

    let (relay, mut ws) =
        common::connect_relay(data.path().to_path_buf(), "ui-token", script).await;
    let (_git, project_id) = common::create_project(&mut ws, "LiveIdentity").await;

    let domain_project = ProjectId::from_str(project_id.as_str()).expect("project id");
    let token = "coord-identity-token";
    relay
        .mcp_tokens
        .insert(
            token,
            McpCaller {
                agent_id: AgentId::from_str("00000000-0000-0000-0000-0000000000aa").unwrap(),
                project_id: domain_project,
                toolset: ToolsetKind::Coordinator,
            },
        )
        .unwrap();

    let (status, body) = common::call_tool(
        relay.mcp_router.clone(),
        token,
        "update_project",
        &json!({
            "description": "Live from MCP",
            "icon_emoji": "🚀",
            "icon_color": "blue",
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "update_project: {body}");
    let text = common::tool_text(&body);
    assert!(
        text.contains("user can undo"),
        "update_project should mention undo: {text}"
    );

    let mut saw_saved = false;
    let mut saw_identity = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while tokio::time::Instant::now() < deadline && !(saw_saved && saw_identity) {
        let Some(message) =
            kas_server::testing::recv_server_timeout(&mut ws, Duration::from_millis(500)).await
        else {
            break;
        };
        match message {
            ServerMessage::Event {
                event: Event::ProjectSaved { project },
            } if project.id == project_id
                && project.description.as_deref() == Some("Live from MCP") =>
            {
                saw_saved = true;
            }
            ServerMessage::Event {
                event: Event::ProjectIdentityChangedByCoordinator { project },
            } if project.id == project_id
                && project.description.as_deref() == Some("Live from MCP") =>
            {
                saw_identity = true;
            }
            ServerMessage::Event { .. } | ServerMessage::Response { .. } => {}
            other => panic!("unexpected frame while waiting for identity events: {other:?}"),
        }
    }
    assert!(saw_saved, "project_saved was not delivered on /ui");
    assert!(
        saw_identity,
        "project_identity_changed_by_coordinator was not delivered on /ui"
    );
}
