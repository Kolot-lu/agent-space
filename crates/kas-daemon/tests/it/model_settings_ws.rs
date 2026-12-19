//! MCP `set_role_model` must push `model_settings_changed` to connected `/ui` clients.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_protocol::Event;
use serde_json::json;
use std::time::Duration;

#[tokio::test]
async fn mcp_set_role_model_broadcasts_model_settings_changed() {
    let mut fx = crate::common::connect_coordinator_relay(
        "LiveModels",
        "coord-models-token",
        "00000000-0000-0000-0000-0000000000bb",
    )
    .await;
    let project_id = fx.project_id.clone();
    let token = "coord-models-token";

    let text = crate::common::call_tool_ok(
        fx.relay.mcp_router.clone(),
        token,
        "set_role_model",
        &json!({
            "role": "backend",
            "provider": "fake",
            "model": "fake-model",
        }),
    )
    .await;
    assert!(
        text.contains("backend") || text.contains("fake-model"),
        "unexpected set_role_model text: {text}"
    );

    let saw = crate::common::await_event(&mut fx.ws, Duration::from_secs(3), |event| {
        matches!(
            event,
            Event::ModelSettingsChanged {
                project: Some(id)
            } if id == &project_id
        )
    })
    .await;
    assert!(
        saw,
        "model_settings_changed with project was not delivered on /ui"
    );
}
