//! MCP `set_role_model` must push `model_settings_changed` to connected `/ui` clients.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use kas_protocol::Event;
use serde_json::json;
use std::time::Duration;

#[tokio::test]
async fn mcp_set_role_model_broadcasts_model_settings_changed() {
    let data = tempfile::tempdir().expect("data dir");
    let script = data.path().join("script.json");
    std::fs::write(&script, r#"{"session_id":"fake","turns":[]}"#).expect("script");

    let (relay, mut ws) =
        common::connect_relay(data.path().to_path_buf(), "ui-token", script).await;
    let (_git, project_id) = common::create_project(&mut ws, "LiveModels").await;
    let token = "coord-models-token";
    common::insert_coordinator_token(
        &relay,
        token,
        &project_id,
        "00000000-0000-0000-0000-0000000000bb",
    );

    let text = common::call_tool_ok(
        relay.mcp_router.clone(),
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

    let saw = common::await_event(&mut ws, Duration::from_secs(3), |event| {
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
