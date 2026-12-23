//! Paired devices in the maintenance session: Full control updates, view-only only reads.

use super::support::{client, closed_within, daemon_key, handshake_frames, paired, serve_remote};
use crate::ws_client::maintenance::{ask, check_then_apply};
use kas_domain::DevicePermission as Domain;
use kas_protocol::{ErrorCode, PROTOCOL_VERSION, ServerMessage, UpdatePhase};
use kas_server::testing::{UiHarness, WsStream};
use std::time::Duration;

/// A paired device whose app speaks another protocol, after the mismatch rejection.
async fn open_old(permission: Domain) -> (UiHarness, WsStream) {
    let harness = serve_remote(None).await;
    let keys = client(1);
    paired(&harness, &keys, permission).await;
    let (mut ws, _, first) =
        handshake_frames(&harness, &keys, daemon_key(), PROTOCOL_VERSION + 1).await;
    match first {
        ServerMessage::Rejected { error } => assert_eq!(error.code, ErrorCode::VersionMismatch),
        other => panic!("expected the mismatch rejection, got {other:?}"),
    }
    let hello = crate::ws_client::maintenance::next_text(&mut ws)
        .await
        .expect("hello");
    assert!(hello.contains("maintenance_hello"), "{hello}");
    (harness, ws)
}

#[tokio::test]
async fn a_full_control_device_checks_and_applies() {
    let (harness, mut ws) = open_old(Domain::Full).await;
    harness.update.feed.offer(Some("1.2.0"));
    let (checked, applied) = check_then_apply(&mut ws, "1.2.0").await;
    assert_eq!(checked.maintenance_status.phase, UpdatePhase::Ready);
    assert_eq!(applied.maintenance_status.phase, UpdatePhase::Applying);
    let rows = harness.remote.list_audit(10, None).await.unwrap();
    assert!(rows.iter().any(
        |row| row.command == "MaintenanceApply" && row.outcome == kas_domain::AuditOutcome::Ok
    ));
}

#[tokio::test]
async fn a_view_only_device_reads_but_cannot_apply() {
    let (harness, mut ws) = open_old(Domain::ViewOnly).await;
    harness.update.feed.offer(Some("1.2.0"));
    assert!(ask(&mut ws, r#"{"maintenance":"status"}"#).await.is_some());
    assert!(ask(&mut ws, r#"{"maintenance":"check"}"#).await.is_none());
    assert!(closed_within(&mut ws, Duration::from_secs(2)).await);
    assert_eq!(harness.update.installer_calls(), Vec::<String>::new());
}
