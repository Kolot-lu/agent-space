//! First-frame dispatch: token, device and pairing handshakes.

use super::UiState;
use super::auth_device::{self, DeviceHello, PairRequest};
use super::auth_token;
use super::frames::{Sender, reject};
use crate::handle::Session;
use axum::extract::ws::{Message, WebSocket};
use futures_util::StreamExt;
use futures_util::stream::SplitStream;
use kas_protocol::{ClientMessage, ErrorCode};

/// Client name the UI app sends in its hello; only it clears the keep-running choice.
pub(crate) const APP_CLIENT: &str = "kas-ui";

/// Reads the first frame as a client message. `None` after the peer was told why it is refused.
async fn first_frame(
    sender: &mut Sender,
    receiver: &mut SplitStream<WebSocket>,
) -> Option<ClientMessage> {
    let first = receiver.next().await?;
    let Ok(Message::Text(text)) = first else {
        let _ = reject(sender, ErrorCode::BadRequest, "expected a text hello frame").await;
        return None;
    };
    match serde_json::from_str::<ClientMessage>(&text) {
        Ok(message) => Some(message),
        Err(err) => {
            let message = format!("invalid hello json: {err}");
            let _ = reject(sender, ErrorCode::BadRequest, &message).await;
            None
        }
    }
}

/// Runs the device handshake for a connection that may only be a paired device: a token or
/// pairing first frame is refused.
pub(super) async fn device_only(
    sender: &mut Sender,
    receiver: &mut SplitStream<WebSocket>,
    state: &UiState,
) -> Option<Session> {
    let first = first_frame(sender, receiver).await?;
    match device(sender, receiver, state, first).await? {
        (session, false) => Some(session),
        // Port forwards have no maintenance mode.
        (_, true) => None,
    }
}

/// Runs the handshake when `first` is a `DeviceHello`, and refuses anything else.
async fn device(
    sender: &mut Sender,
    receiver: &mut SplitStream<WebSocket>,
    state: &UiState,
    first: ClientMessage,
) -> Option<(Session, bool)> {
    let ClientMessage::DeviceHello {
        protocol_version,
        client_key,
        nonce_c,
        client: _,
    } = first
    else {
        let message = "first frame must be a device hello";
        let _ = reject(sender, ErrorCode::BadRequest, message).await;
        return None;
    };
    let hello = DeviceHello {
        protocol_version,
        client_key,
        nonce_c,
    };
    auth_device::handshake(sender, receiver, &state.remote, &state.identity, hello).await
}

/// Reads the first frame and runs the matching handshake. `None` means the connection ends;
/// the flag marks an authenticated peer whose protocol differs (maintenance only).
pub(super) async fn authenticate(
    sender: &mut Sender,
    receiver: &mut SplitStream<WebSocket>,
    peer_is_loopback: bool,
    state: &UiState,
) -> Option<(Session, bool)> {
    match first_frame(sender, receiver).await? {
        ClientMessage::Hello {
            protocol_version,
            token,
            client,
        } => {
            let app = client == APP_CLIENT;
            let accepted = auth_token::accept(
                sender,
                protocol_version,
                &token,
                state.token.as_ref(),
                peer_is_loopback,
                &state.identity,
            )
            .await;
            accepted.map(|mismatch| (Session::Local { app }, mismatch))
        }
        first @ ClientMessage::DeviceHello { .. } => device(sender, receiver, state, first).await,
        ClientMessage::PairRequest {
            protocol_version,
            code,
            client_key,
            client_name,
        } => {
            let request = PairRequest {
                protocol_version,
                code: code.as_str().to_owned(),
                client_key,
                client_name,
            };
            auth_device::pair(sender, &state.remote, &state.identity, request).await;
            None
        }
        _ => {
            let _ = reject(sender, ErrorCode::BadRequest, "first frame must be hello").await;
            None
        }
    }
}
