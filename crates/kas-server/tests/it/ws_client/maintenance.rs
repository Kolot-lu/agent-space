//! The maintenance session: a version-mismatched but authenticated peer may only update.

use super::*;
use futures_util::{SinkExt, StreamExt};
use kas_protocol::{MaintenanceHello, MaintenanceReply, UpdatePhase};
use kas_server::testing::WsStream;
use tokio_tungstenite::tungstenite::Message;

const OLD_PROTOCOL: u32 = PROTOCOL_VERSION + 1;

pub(crate) async fn next_text(ws: &mut WsStream) -> Option<String> {
    loop {
        match ws.next().await? {
            Ok(Message::Text(text)) => return Some(text.to_string()),
            Ok(Message::Ping(_)) => {}
            _ => return None,
        }
    }
}

/// Opens a token session that announces a different protocol and returns it after the
/// mismatch rejection and the hello.
async fn mismatched(harness: &UiHarness) -> (WsStream, MaintenanceHello) {
    let mut ws = connect(&harness.url).await;
    send_client(
        &mut ws,
        &ClientMessage::Hello {
            protocol_version: OLD_PROTOCOL,
            token: "secret".into(),
            client: "old-app".into(),
        },
    )
    .await;
    assert_rejected_mismatch(&mut ws).await;
    let hello = serde_json::from_str(&next_text(&mut ws).await.expect("hello frame")).unwrap();
    (ws, hello)
}

async fn assert_rejected_mismatch(ws: &mut WsStream) {
    match recv_server(ws).await {
        ServerMessage::Rejected { error } => assert_eq!(error.code, ErrorCode::VersionMismatch),
        other => panic!("expected the mismatch rejection, got {other:?}"),
    }
}

pub(crate) async fn ask(ws: &mut WsStream, request: &str) -> Option<MaintenanceReply> {
    ws.send(Message::Text(request.to_owned().into()))
        .await
        .ok()?;
    serde_json::from_str(&next_text(ws).await?).ok()
}

/// Checks, then asks to apply `version`; returns both replies.
pub(crate) async fn check_then_apply(
    ws: &mut WsStream,
    version: &str,
) -> (MaintenanceReply, MaintenanceReply) {
    let checked = ask(ws, r#"{"maintenance":"check"}"#).await.unwrap();
    let request = format!(r#"{{"maintenance":"apply","version":"{version}"}}"#);
    (checked, ask(ws, &request).await.unwrap())
}

#[tokio::test]
async fn a_mismatch_announces_the_daemon_and_keeps_the_socket() {
    let harness = serve("secret").await;
    let (mut ws, hello) = mismatched(&harness).await;
    let daemon = hello.maintenance_hello;
    assert_eq!(daemon.server_protocol, PROTOCOL_VERSION);
    assert_eq!(daemon.build_id, "test-build");
    let reply = ask(&mut ws, r#"{"maintenance":"status"}"#)
        .await
        .expect("reply");
    let status = reply.maintenance_status;
    assert_eq!(
        status.daemon_version,
        kas_server::testing::UPDATE_TEST_VERSION
    );
    assert_eq!(status.phase, UpdatePhase::Idle);
    assert!(status.can_install);
}

#[tokio::test]
async fn a_wrong_token_never_learns_about_the_mismatch() {
    let harness = serve("secret").await;
    let mut ws = connect(&harness.url).await;
    send_client(
        &mut ws,
        &ClientMessage::Hello {
            protocol_version: OLD_PROTOCOL,
            token: "wrong".into(),
            client: "old-app".into(),
        },
    )
    .await;
    match recv_server(&mut ws).await {
        ServerMessage::Rejected { error } => assert_eq!(error.code, ErrorCode::Unauthorized),
        other => panic!("expected unauthorized, got {other:?}"),
    }
}

#[tokio::test]
async fn check_and_apply_update_the_daemon_through_maintenance() {
    let harness = serve("secret").await;
    harness.update.feed.offer(Some("1.2.0"));
    let (mut ws, _) = mismatched(&harness).await;
    let (checked, applied) = check_then_apply(&mut ws, "1.2.0").await;
    assert_eq!(checked.maintenance_status.phase, UpdatePhase::Ready);
    assert_eq!(
        checked.maintenance_status.available.as_deref(),
        Some("1.2.0")
    );
    assert_eq!(applied.maintenance_status.phase, UpdatePhase::Applying);
    let calls = harness.update.installer_calls();
    assert!(calls.contains(&"swap:1.2.0".to_owned()), "{calls:?}");
    assert_eq!(calls.last().map(String::as_str), Some("restart"));
}

#[tokio::test]
async fn an_apply_for_the_wrong_version_changes_nothing() {
    let harness = serve("secret").await;
    harness.update.feed.offer(Some("1.2.0"));
    let (mut ws, _) = mismatched(&harness).await;
    let (_, reply) = check_then_apply(&mut ws, "9.9.9").await;
    assert_eq!(reply.maintenance_status.phase, UpdatePhase::Ready);
    assert!(
        !harness
            .update
            .installer_calls()
            .contains(&"restart".to_owned())
    );
}

#[tokio::test]
async fn anything_else_closes_the_connection() {
    for frame in [
        r#"{"type":"request","id":1,"command":{"type":"list_projects"}}"#,
        r#"{"maintenance":"reboot"}"#,
        "not json",
    ] {
        let harness = serve("secret").await;
        let (mut ws, _) = mismatched(&harness).await;
        assert!(ask(&mut ws, frame).await.is_none(), "{frame}");
        assert!(next_text(&mut ws).await.is_none(), "{frame}");
    }
}
