//! MCP `update_project` must push identity events to connected `/ui` clients.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_protocol::{Event, ServerMessage};
use serde_json::json;
use std::time::Duration;

#[tokio::test]
async fn mcp_update_project_broadcasts_saved_and_coordinator_identity() {
    let mut fx = crate::common::connect_coordinator_relay(
        "LiveIdentity",
        "coord-identity-token",
        "00000000-0000-0000-0000-0000000000aa",
    )
    .await;
    let project_id = fx.project_id.clone();
    let token = "coord-identity-token";

    let text = crate::common::call_tool_ok(
        fx.relay.mcp_router.clone(),
        token,
        "update_project",
        &json!({
            "description": "Live from MCP",
            "icon_emoji": "🚀",
            "icon_color": "blue",
        }),
    )
    .await;
    assert!(
        text.contains("user can undo"),
        "update_project should mention undo: {text}"
    );

    let mut saw_saved = false;
    let mut saw_identity = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while tokio::time::Instant::now() < deadline && !(saw_saved && saw_identity) {
        let Some(message) =
            kas_server::testing::recv_server_timeout(&mut fx.ws, Duration::from_millis(500)).await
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
