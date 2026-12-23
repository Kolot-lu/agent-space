//! Outbound frame helpers shared by the handshake paths.

use axum::extract::ws::{Message, WebSocket};
use futures_util::SinkExt;
use futures_util::stream::SplitSink;
use kas_protocol::{ApiError, ErrorCode, ServerMessage};

pub(super) type Sender = SplitSink<WebSocket, Message>;

pub(super) async fn reject(sender: &mut Sender, code: ErrorCode, message: &str) -> Result<(), ()> {
    reject_with(
        sender,
        ApiError {
            code,
            message: message.to_owned(),
        },
    )
    .await
}

pub(super) async fn reject_with(sender: &mut Sender, error: ApiError) -> Result<(), ()> {
    send_json(sender, &ServerMessage::Rejected { error }).await
}

/// Rejects a protocol mismatch of an authenticated peer, then announces the maintenance session.
pub(super) async fn announce_mismatch(
    sender: &mut Sender,
    client_protocol: u32,
    identity: &crate::DaemonIdentity,
) -> Result<(), ()> {
    let message = format!(
        "client protocol {client_protocol}, server {} (daemon {})",
        kas_protocol::PROTOCOL_VERSION,
        identity.version
    );
    reject(sender, ErrorCode::VersionMismatch, &message).await?;
    let hello = kas_protocol::MaintenanceHello {
        maintenance_hello: kas_protocol::MaintenanceDaemon {
            server_protocol: kas_protocol::PROTOCOL_VERSION,
            daemon_version: identity.version.clone(),
            build_id: identity.build_id.clone(),
        },
    };
    let payload = serde_json::to_string(&hello).map_err(|_| ())?;
    send_text(sender, &payload).await
}

pub(super) async fn send_text(sender: &mut Sender, text: &str) -> Result<(), ()> {
    sender
        .send(Message::Text(text.to_owned().into()))
        .await
        .map_err(|_| ())
}

pub(super) async fn send_json(sender: &mut Sender, message: &ServerMessage) -> Result<(), ()> {
    let payload = serde_json::to_string(message).map_err(|_| ())?;
    sender
        .send(Message::Text(payload.into()))
        .await
        .map_err(|_| ())
}
