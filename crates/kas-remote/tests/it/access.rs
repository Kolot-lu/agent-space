//! Who may talk to the sidecar and which files it keeps private.

use kas_protocol::{
    ControlClientMessage, ControlServerMessage, ErrorCode, PROTOCOL_VERSION, ServerMessage,
};
use kas_remote::testing::{Rig, Ws, recv_text, send_text};
use kas_remote::{ConnectError, DirectOpener, Sidecar, SidecarOptions};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio_tungstenite::connect_async;

async fn control_socket(rig: &Rig) -> Ws {
    connect_async(format!("ws://{}/control", rig.addr))
        .await
        .expect("connect")
        .0
}

/// Sends `first` as the opening frame and returns the error the sidecar rejects it with.
async fn rejection_for(rig: &Rig, first: String) -> ErrorCode {
    let mut ws = control_socket(rig).await;
    send_text(&mut ws, first).await;
    let reply: ControlServerMessage =
        serde_json::from_str(&recv_text(&mut ws).await.unwrap()).unwrap();
    match reply {
        ControlServerMessage::Rejected { error } => error.code,
        other => panic!("expected a rejection, got {other:?}"),
    }
}

#[tokio::test]
async fn control_refuses_a_wrong_token_and_a_missing_hello() {
    let rig = Rig::start().await;
    let hello = ControlClientMessage::Hello {
        protocol_version: PROTOCOL_VERSION,
        token: "not-the-token".into(),
        client: "test".into(),
    };
    let wrong = serde_json::to_string(&hello).unwrap();
    assert_eq!(rejection_for(&rig, wrong).await, ErrorCode::Unauthorized);
    let list = r#"{"type":"request","id":1,"request":{"type":"list_devices"}}"#;
    assert_eq!(
        rejection_for(&rig, list.into()).await,
        ErrorCode::BadRequest
    );
    rig.stop().await;
}

#[tokio::test]
async fn the_proxy_refuses_a_wrong_token_and_an_unknown_device() {
    let rig = Rig::start().await;
    let (_, first) = rig.proxy("nothing", "wrong").await;
    assert!(matches!(
        first,
        ServerMessage::Rejected { error } if error.code == ErrorCode::Unauthorized
    ));
    let (_, first) = rig.proxy("nothing", &rig.token).await;
    assert!(matches!(
        first,
        ServerMessage::Rejected { error } if error.code == ErrorCode::NotFound
    ));
    rig.stop().await;
}

#[tokio::test]
async fn a_non_loopback_listen_address_is_refused() {
    let dir = tempfile::tempdir().expect("dir");
    let mut options = SidecarOptions::new(dir.path().to_path_buf(), Arc::new(DirectOpener));
    options.listen = SocketAddr::from(([0, 0, 0, 0], 0));
    let Err(err) = Sidecar::bind(options).await else {
        panic!("must refuse");
    };
    assert!(matches!(err, ConnectError::NotLoopback(_)));
    assert!(!dir.path().join("connect.token").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn every_secret_file_is_private() {
    use super::fake_daemon::{Behaviour, GOOD_CODE, start};
    use kas_remote::testing::device_of;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;
    let fake = start(2, Behaviour::Normal, Duration::ZERO).await;
    let rig = Rig::start().await;
    let mut control = rig.control().await;
    device_of(control.add("vps", &fake.url(), GOOD_CODE).await);
    for name in ["client.key", "connect.token", "devices.json"] {
        let mode = std::fs::metadata(rig.dir.join(name))
            .expect(name)
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "{name}");
    }
    rig.stop().await;
}
