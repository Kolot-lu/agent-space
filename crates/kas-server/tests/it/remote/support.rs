//! Server and client helpers for the device protocol.

use futures_util::StreamExt;
use kas_domain::{ClientKey, DevicePermission as Domain};
use kas_protocol::{ClientMessage, DevicePermission, ErrorCode, PROTOCOL_VERSION, ServerMessage};
use kas_remote::{ClientHandshake, DeviceKeys, Ed25519DeviceCrypto};
use kas_server::DeviceFolders;
use kas_server::testing::{
    RemoteOptions, UiHarness, WsStream, connect, recv_server, send_client, serve_ui_with,
};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use super::super::ws_client::FakeConnector;

pub(crate) const DAEMON_SEED: [u8; 32] = [9; 32];

pub(crate) fn daemon_key() -> ClientKey {
    DeviceKeys::from_seed(&DAEMON_SEED).public_key()
}

pub(crate) async fn serve_remote(peer: Option<SocketAddr>) -> UiHarness {
    serve_remote_with(peer, None).await
}

pub(crate) async fn serve_remote_with(
    peer: Option<SocketAddr>,
    folders: Option<Arc<DeviceFolders>>,
) -> UiHarness {
    let crypto = Ed25519DeviceCrypto::new(DeviceKeys::from_seed(&DAEMON_SEED));
    serve_ui_with(
        "secret",
        Arc::new(FakeConnector::new()),
        RemoteOptions {
            crypto: Some(Arc::new(crypto)),
            peer,
            folders,
        },
    )
    .await
}

pub(crate) fn client(seed: u8) -> DeviceKeys {
    DeviceKeys::from_seed(&[seed; 32])
}

fn b64(bytes: &[u8]) -> String {
    ClientKeyB64::encode(bytes)
}

struct ClientKeyB64;

impl ClientKeyB64 {
    fn encode(bytes: &[u8]) -> String {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(bytes)
    }

    fn decode<const N: usize>(text: &str) -> [u8; N] {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD
            .decode(text)
            .expect("base64")
            .try_into()
            .expect("length")
    }
}

/// Redeems a fresh code for `keys`; returns the reply frame.
pub(crate) async fn pair_with(
    harness: &UiHarness,
    keys: &DeviceKeys,
    permission: kas_domain::DevicePermission,
    code: Option<String>,
) -> ServerMessage {
    let code = code.unwrap_or_else(|| harness.remote.create_code(permission, None).code);
    let mut ws = connect(&harness.url).await;
    send_client(
        &mut ws,
        &ClientMessage::PairRequest {
            protocol_version: PROTOCOL_VERSION,
            code: kas_protocol::SensitiveString::new(code),
            client_key: keys.public_key().to_b64(),
            client_name: "laptop".into(),
        },
    )
    .await;
    recv_server(&mut ws).await
}

/// Pairs `keys` and asserts success.
pub(crate) async fn paired(
    harness: &UiHarness,
    keys: &DeviceKeys,
    permission: kas_domain::DevicePermission,
) {
    match pair_with(harness, keys, permission, None).await {
        ServerMessage::PairAccepted {
            daemon_key: key, ..
        } => {
            assert_eq!(key, daemon_key().to_b64());
        }
        other => panic!("expected pair accepted, got {other:?}"),
    }
}

pub(crate) struct Opened {
    pub(crate) ws: WsStream,
    pub(crate) welcome: ServerMessage,
    pub(crate) proof: String,
}

/// Runs the full client handshake against `pinned`.
pub(crate) async fn device_connect(
    harness: &UiHarness,
    keys: &DeviceKeys,
    pinned: ClientKey,
) -> Result<Opened, Box<ServerMessage>> {
    device_connect_with(harness, keys, pinned, PROTOCOL_VERSION).await
}

/// Like [`device_connect`], announcing protocol version `protocol_version`.
pub(crate) async fn device_connect_with(
    harness: &UiHarness,
    keys: &DeviceKeys,
    pinned: ClientKey,
    protocol_version: u32,
) -> Result<Opened, Box<ServerMessage>> {
    let (ws, proof, first) = handshake_frames(harness, keys, pinned, protocol_version).await;
    match first {
        welcome @ ServerMessage::Welcome { .. } => Ok(Opened { ws, welcome, proof }),
        other => Err(Box::new(other)),
    }
}

/// Runs the handshake and returns the socket, the proof and the frame that follows it.
pub(crate) async fn handshake_frames(
    harness: &UiHarness,
    keys: &DeviceKeys,
    pinned: ClientKey,
    protocol_version: u32,
) -> (WsStream, String, ServerMessage) {
    let mut ws = connect(&harness.url).await;
    let attempt = ClientHandshake::new(keys, pinned).expect("nonce");
    send_client(
        &mut ws,
        &ClientMessage::DeviceHello {
            protocol_version,
            client_key: attempt.client_key().to_b64(),
            nonce_c: b64(&attempt.nonce_c()),
            client: "kas-server-test".into(),
        },
    )
    .await;
    let ServerMessage::DeviceChallenge {
        daemon_key,
        nonce_s,
        sig_s,
    } = recv_server(&mut ws).await
    else {
        panic!("expected a challenge");
    };
    let daemon = ClientKey::from_bytes(ClientKeyB64::decode(&daemon_key));
    let sig = attempt
        .prove(
            &daemon,
            &ClientKeyB64::decode(&nonce_s),
            &ClientKeyB64::decode(&sig_s),
        )
        .expect("daemon proof");
    let proof = b64(&sig);
    send_client(
        &mut ws,
        &ClientMessage::DeviceProof {
            sig_c: proof.clone(),
        },
    )
    .await;
    let first = recv_server(&mut ws).await;
    (ws, proof, first)
}

pub(crate) fn permission_of(welcome: &ServerMessage) -> Option<DevicePermission> {
    match welcome {
        ServerMessage::Welcome { permission, .. } => *permission,
        _ => None,
    }
}

pub(crate) fn assert_unauthorized(frame: &ServerMessage) -> String {
    match frame {
        ServerMessage::Rejected { error } => {
            assert_eq!(error.code, ErrorCode::Unauthorized);
            error.message.clone()
        }
        other => panic!("expected rejection, got {other:?}"),
    }
}

/// Whether the server closes the socket within `wait` (ignoring pings and events).
pub(crate) async fn closed_within(ws: &mut WsStream, wait: Duration) -> bool {
    let end = tokio::time::Instant::now() + wait;
    loop {
        let left = end.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(left, ws.next()).await {
            Err(_) => return false,
            Ok(None | Some(Err(_) | Ok(tokio_tungstenite::tungstenite::Message::Close(_)))) => {
                return true;
            }
            Ok(Some(Ok(_))) => {}
        }
    }
}

/// Starts a harness, pairs device key 1 with `permission` and opens its session.
pub(crate) async fn open_paired(permission: Domain) -> (UiHarness, DeviceKeys, Opened) {
    let harness = serve_remote(None).await;
    let keys = client(1);
    paired(&harness, &keys, permission).await;
    let opened = device_connect(&harness, &keys, daemon_key())
        .await
        .expect("open");
    (harness, keys, opened)
}
