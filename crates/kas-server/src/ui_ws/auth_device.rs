//! Device handshake (signed challenge) and the pairing exchange.

use super::auth_token::welcome;
use super::frames::{Sender, announce_mismatch, reject, reject_with, send_json};
use crate::DaemonIdentity;
use crate::handle::Session;
use crate::mapping;
use axum::extract::ws::{Message, WebSocket};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use futures_util::StreamExt;
use futures_util::stream::SplitStream;
use kas_app::{PairError, RemoteAccessService};
use kas_domain::ClientKey;
use kas_protocol::{ClientMessage, ErrorCode, PROTOCOL_VERSION, ServerMessage};
use std::time::Duration;

const PROOF_TIMEOUT: Duration = Duration::from_secs(10);

type Receiver = SplitStream<WebSocket>;

fn decode<const N: usize>(text: &str) -> Option<[u8; N]> {
    STANDARD.decode(text).ok()?.try_into().ok()
}

async fn version_ok(sender: &mut Sender, protocol_version: u32, identity: &DaemonIdentity) -> bool {
    if protocol_version == PROTOCOL_VERSION {
        return true;
    }
    let message = format!(
        "client protocol {protocol_version}, server {PROTOCOL_VERSION} (daemon {})",
        identity.version
    );
    let _ = reject(sender, ErrorCode::VersionMismatch, &message).await;
    false
}

async fn bad_request<T>(sender: &mut Sender, message: &str) -> Option<T> {
    let _ = reject(sender, ErrorCode::BadRequest, message).await;
    None
}

async fn denied<T>(sender: &mut Sender) -> Option<T> {
    let _ = reject_with(sender, mapping::unauthorized()).await;
    None
}

/// Runs `DeviceHello` → `DeviceChallenge` → `DeviceProof` → `Welcome`. The flag is true when
/// the protocol differs: the device is authenticated but may only use maintenance.
pub(super) async fn handshake(
    sender: &mut Sender,
    receiver: &mut Receiver,
    remote: &RemoteAccessService,
    identity: &DaemonIdentity,
    hello: DeviceHello,
) -> Option<(Session, bool)> {
    let mismatch = hello.protocol_version != PROTOCOL_VERSION;
    let key = decode::<32>(&hello.client_key).map(ClientKey::from_bytes);
    let nonce_c = decode::<32>(&hello.nonce_c);
    let (Some(key), Some(nonce_c)) = (key, nonce_c) else {
        return bad_request(sender, "invalid device hello").await;
    };
    let challenge = remote.challenge(&key, &nonce_c);
    let frame = ServerMessage::DeviceChallenge {
        daemon_key: challenge.daemon_key.to_b64(),
        nonce_s: STANDARD.encode(challenge.nonce_s),
        sig_s: STANDARD.encode(challenge.sig_s),
    };
    send_json(sender, &frame).await.ok()?;
    let Some(sig_c) = read_proof(receiver).await else {
        return denied(sender).await;
    };
    let Ok(session) = remote.verify_proof(&key, &challenge.nonce_s, &sig_c).await else {
        return denied(sender).await;
    };
    let opened = Session::Device {
        key,
        name: session.name,
    };
    if mismatch {
        announce_mismatch(sender, hello.protocol_version, identity)
            .await
            .ok()?;
        return Some((opened, true));
    }
    let permission = Some(mapping::permission_to_wire(session.permission));
    send_json(sender, &welcome(identity, permission))
        .await
        .ok()?;
    Some((opened, false))
}

async fn read_proof(receiver: &mut Receiver) -> Option<[u8; 64]> {
    let frame = tokio::time::timeout(PROOF_TIMEOUT, receiver.next())
        .await
        .ok()??;
    let Ok(Message::Text(text)) = frame else {
        return None;
    };
    match serde_json::from_str::<ClientMessage>(&text) {
        Ok(ClientMessage::DeviceProof { sig_c }) => decode::<64>(&sig_c),
        _ => None,
    }
}

/// Redeems a pairing code (first frame only), answers, and leaves the connection to close.
pub(super) async fn pair(
    sender: &mut Sender,
    remote: &RemoteAccessService,
    identity: &DaemonIdentity,
    request: PairRequest,
) {
    if !version_ok(sender, request.protocol_version, identity).await {
        return;
    }
    let Some(key) = decode::<32>(&request.client_key).map(ClientKey::from_bytes) else {
        let _ = reject(sender, ErrorCode::BadRequest, "invalid client key").await;
        return;
    };
    match remote.pair(&request.code, key, &request.client_name).await {
        Ok(accepted) => {
            let frame = ServerMessage::PairAccepted {
                daemon_key: accepted.daemon_key.to_b64(),
                daemon_name: accepted.daemon_name,
                permission: mapping::permission_to_wire(accepted.permission),
            };
            let _ = send_json(sender, &frame).await;
        }
        Err(PairError::Unauthorized) => {
            let _ = reject(sender, ErrorCode::Unauthorized, "pairing code rejected").await;
        }
        Err(PairError::RateLimited) => {
            let _ = reject(sender, ErrorCode::RateLimited, "too many pairing attempts").await;
        }
        Err(PairError::Invalid(_)) => {
            let _ = reject(sender, ErrorCode::BadRequest, "invalid client name").await;
        }
        Err(PairError::App(_)) => {
            let _ = reject(sender, ErrorCode::Internal, "pairing failed").await;
        }
    }
}

/// Fields of `DeviceHello`.
pub(super) struct DeviceHello {
    pub(super) protocol_version: u32,
    pub(super) client_key: String,
    pub(super) nonce_c: String,
}

/// Fields of `PairRequest`.
pub(super) struct PairRequest {
    pub(super) protocol_version: u32,
    pub(super) code: String,
    pub(super) client_key: String,
    pub(super) client_name: String,
}
