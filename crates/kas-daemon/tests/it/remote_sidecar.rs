//! The sidecar against a real composed daemon: pairing, relaying and revocation.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use crate::common::{
    await_response, compose, compose_options, create_project, hello_and_welcome, spawn_router,
};
use kas_protocol::{
    Command, CommandOutput, ControlOutcome, ControlOutput, ControlRequest, DevicePermission,
    ErrorCode, Outcome, RequestId, ServerMessage,
};
use kas_remote::testing::{Control, Rig, Ws, device_of, recv_text, send_text};
use kas_remote::{DeviceKeys, IrohAcceptor, IrohSettings};
use kas_server::testing::{WsStream, connect, recv_server, send_request};
use std::collections::VecDeque;
use std::net::SocketAddr;

const UI_TOKEN: &str = "ui-token";

pub(crate) struct Daemon {
    pub(crate) addr: SocketAddr,
    pub(crate) data: tempfile::TempDir,
}

async fn start_daemon() -> Daemon {
    start_daemon_with(None).await.0
}

/// A composed daemon, optionally with iroh on; returns its endpoint when it has one.
pub(crate) async fn start_daemon_with(
    iroh: Option<IrohSettings>,
) -> (Daemon, Option<IrohAcceptor>) {
    start_daemon_listing(iroh, None).await
}

/// Like [`start_daemon_with`], with the servers Preview sees set by the test.
pub(crate) async fn start_daemon_listing(
    iroh: Option<IrohSettings>,
    preview_ports: Option<kas_app::PreviewPorts>,
) -> (Daemon, Option<IrohAcceptor>) {
    let data = tempfile::tempdir().expect("data");
    let mut options = compose_options(&data, UI_TOKEN);
    options.config.iroh = iroh;
    options.preview_ports = preview_ports;
    let composed = compose(options).await.expect("compose");
    let acceptor = composed.iroh.clone();
    let (router, listener) = composed.into_router_and_listener();
    let daemon = Daemon {
        addr: spawn_router(listener, router),
        data,
    };
    (daemon, acceptor)
}

pub(crate) async fn local_session(daemon: &Daemon) -> WsStream {
    let mut ws = connect(&format!("ws://{}/ui", daemon.addr)).await;
    hello_and_welcome(&mut ws, UI_TOKEN).await;
    ws
}

pub(crate) async fn pairing_code(daemon: &Daemon, permission: DevicePermission) -> String {
    let mut ws = local_session(daemon).await;
    let command = Command::CreatePairingCode {
        permission,
        name: None,
    };
    send_request(&mut ws, RequestId(1), command).await;
    match await_response(&mut ws, RequestId(1), &mut VecDeque::new()).await {
        CommandOutput::PairingCode { code } => code.code,
        other => panic!("expected a code, got {other:?}"),
    }
}

/// What the daemon calls itself, as a pairing code reports it.
async fn daemon_name(daemon: &Daemon) -> String {
    let mut ws = local_session(daemon).await;
    let command = Command::CreatePairingCode {
        permission: DevicePermission::Full,
        name: None,
    };
    send_request(&mut ws, RequestId(1), command).await;
    match await_response(&mut ws, RequestId(1), &mut VecDeque::new()).await {
        CommandOutput::PairingCode { code } => code.daemon_name,
        other => panic!("expected a code, got {other:?}"),
    }
}

pub(crate) async fn pair(
    daemon: &Daemon,
    rig: &Rig,
    permission: DevicePermission,
) -> (Control, String) {
    let code = pairing_code(daemon, permission).await;
    let mut control = rig.control().await;
    let url = format!("ws://{}", daemon.addr);
    let record = device_of(control.add("home", &url, &code).await);
    let key = DeviceKeys::load_or_create(&daemon.data.path().join("device.key"))
        .expect("daemon key")
        .public_key();
    assert_eq!(record.daemon_key, key.to_b64());
    assert_eq!(record.permission, permission);
    (control, record.id)
}

/// Response frame for `id` as a JSON value, skipping other frames.
pub(crate) async fn proxy_response(app: &mut Ws, id: RequestId) -> serde_json::Value {
    loop {
        let text = recv_text(app).await.expect("frame");
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        if value["type"] == "response" && value["id"] == serde_json::json!(id.0) {
            return value;
        }
    }
}

pub(crate) async fn local_response(ws: &mut WsStream) -> serde_json::Value {
    loop {
        if let response @ ServerMessage::Response { .. } = recv_server(ws).await {
            return serde_json::to_value(response).unwrap();
        }
    }
}

#[tokio::test]
async fn proxied_responses_and_events_equal_the_local_ones() {
    let daemon = start_daemon().await;
    let rig = Rig::start().await;
    let (_control, device) = pair(&daemon, &rig, DevicePermission::Full).await;

    let (mut app, welcome) = rig.proxy(&device, &rig.token).await;
    assert_welcome_permission(&welcome, DevicePermission::Full);

    let mut local = local_session(&daemon).await;
    assert_relay_matches_local(&mut local, &mut app).await;

    let (_git, _project) = create_project(&mut local, "relayed").await;
    loop {
        let text = recv_text(&mut app).await.expect("frame");
        if text.contains(r#""type":"project_saved""#) {
            let value: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(value["event"]["project"]["name"], "relayed");
            break;
        }
    }
    rig.stop().await;
}

#[tokio::test]
async fn a_new_device_takes_the_daemons_name_unless_one_was_typed() {
    let daemon = start_daemon().await;
    let url = format!("ws://{}", daemon.addr);
    let offered = daemon_name(&daemon).await;

    let unnamed = Rig::start().await;
    let code = pairing_code(&daemon, DevicePermission::Full).await;
    let record = device_of(unnamed.control().await.add("", &url, &code).await);
    // A device name holds 64 characters; some machines are called longer than that.
    let expected: String = if offered == kas_protocol::UNNAMED_DAEMON_NAME {
        "Remote device".to_owned()
    } else {
        offered.chars().take(64).collect()
    };
    assert_eq!(record.name, expected);
    unnamed.stop().await;

    let typed = Rig::start().await;
    let code = pairing_code(&daemon, DevicePermission::Full).await;
    let record = device_of(typed.control().await.add("studio-pc", &url, &code).await);
    assert_eq!(record.name, "studio-pc");
    typed.stop().await;
}

#[tokio::test]
async fn a_view_only_pairing_cannot_mutate_through_the_proxy() {
    let daemon = start_daemon().await;
    let rig = Rig::start().await;
    let (_control, device) = pair(&daemon, &rig, DevicePermission::ViewOnly).await;
    let (mut app, welcome) = rig.proxy(&device, &rig.token).await;
    assert_welcome_permission(&welcome, DevicePermission::ViewOnly);
    assert_mutation_forbidden(&mut app).await;
    rig.stop().await;
}

/// A non-read command on a view-only session is answered with `Forbidden`.
/// The welcome frame must carry exactly `expected` as the device permission.
pub(crate) fn assert_welcome_permission(welcome: &ServerMessage, expected: DevicePermission) {
    assert!(
        matches!(welcome, ServerMessage::Welcome { permission, .. } if *permission == Some(expected)),
        "{welcome:?}"
    );
}

/// A request relayed through the proxy gets the same answer as on the local socket.
pub(crate) async fn assert_relay_matches_local(local: &mut WsStream, app: &mut Ws) {
    send_request(local, RequestId(7), Command::ListPairedClients).await;
    let expected = local_response(local).await;
    let request =
        serde_json::json!({"type": "request", "id": 7, "command": {"type": "list_paired_clients"}});
    send_text(app, request.to_string()).await;
    assert_eq!(proxy_response(app, RequestId(7)).await, expected);
}

pub(crate) async fn assert_mutation_forbidden(app: &mut Ws) {
    let request = serde_json::json!({"type": "request", "id": 3, "command": {
        "type": "create_project", "name": "x", "path": "/nonexistent-view-only"}});
    send_text(app, request.to_string()).await;
    let response = proxy_response(app, RequestId(3)).await;
    let outcome: Outcome = serde_json::from_value(response["outcome"].clone()).unwrap();
    let Outcome::Failure { error } = outcome else {
        panic!("must be refused");
    };
    assert_eq!(error.code, ErrorCode::Forbidden);
}

#[tokio::test]
async fn removing_with_revoke_revokes_this_laptop_on_the_daemon() {
    let daemon = start_daemon().await;
    let rig = Rig::start().await;
    let (mut control, device) = pair(&daemon, &rig, DevicePermission::Full).await;
    let outcome = control
        .call(ControlRequest::RemoveDevice {
            device,
            revoke_remote: true,
        })
        .await;
    assert_eq!(
        outcome,
        ControlOutcome::Success {
            output: ControlOutput::Removed {
                revoked_remote: true
            }
        }
    );
    let mut local = local_session(&daemon).await;
    send_request(&mut local, RequestId(2), Command::ListPairedClients).await;
    let listed = local_response(&mut local).await;
    let clients = listed["outcome"]["output"]["clients"]
        .as_array()
        .expect("clients");
    assert_eq!(clients.len(), 1);
    assert!(clients[0]["revoked_at"].is_number(), "{listed}");
    rig.stop().await;
}
