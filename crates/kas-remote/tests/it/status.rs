//! Device status mapping: online with rtt, incompatible, unauthorized, offline.

use super::fake_daemon::{Behaviour, GOOD_CODE, start};
use kas_domain::ClientKey;
use kas_protocol::{
    ConnectPath, DevicePermission, DeviceRecord, DeviceStatus, Transport, UnixMillis,
};
use kas_remote::testing::Rig;
use kas_remote::{DeviceId, DeviceKeys};
use std::time::Duration;

fn prepare(pinned: &ClientKey, url: &str) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().expect("dir");
    let id = DeviceId::from_key(pinned).to_string();
    let record = DeviceRecord {
        id: id.clone(),
        name: "vps".into(),
        daemon_key: pinned.to_b64(),
        transport: Transport::Direct { url: url.into() },
        permission: DevicePermission::Full,
        added_at: UnixMillis(1),
        last_seen: None,
    };
    let file = serde_json::json!({ "devices": [record] });
    std::fs::write(dir.path().join("devices.json"), file.to_string()).expect("write");
    (dir, id)
}

#[tokio::test]
async fn online_reports_the_path_and_a_measured_rtt() {
    let fake = start(2, Behaviour::Normal, Duration::from_millis(40)).await;
    let rig = Rig::start().await;
    let mut control = rig.control().await;
    let record = kas_remote::testing::device_of(control.add("vps", &fake.url(), GOOD_CODE).await);
    let (path, rtt) = control
        .status_where(&record.id, |status| match status {
            DeviceStatus::Online { path, rtt_ms } => Some((*path, *rtt_ms)),
            _ => None,
        })
        .await;
    assert_eq!(path, ConnectPath::Direct);
    assert!(rtt >= 40, "rtt {rtt} should include the 40 ms pong delay");
    rig.stop().await;
}

#[tokio::test]
async fn a_major_version_mismatch_is_incompatible() {
    let fake = start(2, Behaviour::VersionMismatch, Duration::ZERO).await;
    let (dir, id) = prepare(&fake.key, &fake.url());
    let rig = Rig::start_in(dir.path(), Duration::from_millis(50)).await;
    let mut control = rig.control().await;
    let version = control
        .status_where(&id, |status| match status {
            DeviceStatus::Incompatible { daemon_version } => Some(daemon_version.clone()),
            _ => None,
        })
        .await;
    assert_eq!(version.as_deref(), Some("9.9.9"));
    rig.stop().await;
}

#[tokio::test]
async fn a_changed_daemon_key_is_unauthorized_and_never_repinned() {
    let impostor = start(3, Behaviour::Normal, Duration::ZERO).await;
    let pinned = DeviceKeys::from_seed(&[2; 32]).public_key();
    let (dir, id) = prepare(&pinned, &impostor.url());
    let before = std::fs::read(dir.path().join("devices.json")).expect("before");
    let rig = Rig::start_in(dir.path(), Duration::from_millis(50)).await;
    let mut control = rig.control().await;
    control
        .status_where(&id, |status| {
            matches!(status, DeviceStatus::Unauthorized).then_some(())
        })
        .await;
    let after = std::fs::read(rig.dir.join("devices.json")).expect("after");
    assert_eq!(before, after, "the pinned key must stay as it was");
    rig.stop().await;
}

/// Starts a sidecar whose only device lives at `url` and waits for its offline reason.
async fn offline_error(url: &str) -> String {
    let pinned = DeviceKeys::from_seed(&[2; 32]).public_key();
    let (dir, id) = prepare(&pinned, url);
    let rig = Rig::start_in(dir.path(), Duration::from_millis(50)).await;
    let mut control = rig.control().await;
    let error = control
        .status_where(&id, |status| match status {
            DeviceStatus::Offline { error, .. } => Some(error.clone()),
            _ => None,
        })
        .await;
    rig.stop().await;
    error
}

#[tokio::test]
async fn an_unreachable_daemon_is_offline_with_a_reason() {
    // Nothing listens on the discard port of loopback in the test environment.
    assert_ne!(offline_error("ws://127.0.0.1:9").await, "");
}

#[tokio::test]
async fn a_wss_link_really_starts_a_tls_handshake() {
    // A listener that is not TLS: it takes the connection and hangs up on the client hello.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let port = listener.local_addr().expect("addr").port();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            drop(stream);
        }
    });
    let error = offline_error(&format!("wss://127.0.0.1:{port}")).await;
    assert!(error.contains("cannot connect"), "{error}");
    assert!(!error.contains("not compiled"), "TLS is missing: {error}");
    assert!(!error.to_lowercase().contains("url error"), "{error}");
}
