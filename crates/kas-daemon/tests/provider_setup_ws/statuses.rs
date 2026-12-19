//! Provider setup WebSocket: statuses omit planned; key reaches launch.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::support::{
    API_KEY, assert_available_providers, assert_key_is_not_on_the_wire, spawn_claude, start_server,
};

#[tokio::test]
async fn statuses_omit_planned_and_the_key_reaches_launch() {
    let (mut ws, connector) = start_server().await;
    assert_available_providers(&mut ws).await;
    assert_key_is_not_on_the_wire(&mut ws).await;
    spawn_claude(&mut ws).await;
    let spec = connector.launches().into_iter().next().expect("launch");
    assert_eq!(spec.extra_env.get("ANTHROPIC_API_KEY"), Some(API_KEY));
}
