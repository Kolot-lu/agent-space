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

pub(super) async fn send_json(sender: &mut Sender, message: &ServerMessage) -> Result<(), ()> {
    let payload = serde_json::to_string(message).map_err(|_| ())?;
    sender
        .send(Message::Text(payload.into()))
        .await
        .map_err(|_| ())
}
