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

/// Reads the first frame and runs the matching handshake. `None` means the connection ends.
pub(super) async fn authenticate(
    sender: &mut Sender,
    receiver: &mut SplitStream<WebSocket>,
    peer_is_loopback: bool,
    state: &UiState,
) -> Option<Session> {
    let first = receiver.next().await?;
    let Ok(Message::Text(text)) = first else {
        let _ = reject(sender, ErrorCode::BadRequest, "expected a text hello frame").await;
        return None;
    };
    match serde_json::from_str::<ClientMessage>(&text) {
        Ok(ClientMessage::Hello {
            protocol_version,
            token,
            client: _,
        }) => {
            let accepted = auth_token::accept(
                sender,
                protocol_version,
                &token,
                state.token.as_ref(),
                peer_is_loopback,
                &state.identity,
            )
            .await;
            accepted.then_some(Session::Local)
        }
        Ok(ClientMessage::DeviceHello {
            protocol_version,
            client_key,
            nonce_c,
            client: _,
        }) => {
            let hello = DeviceHello {
                protocol_version,
                client_key,
                nonce_c,
            };
            auth_device::handshake(sender, receiver, &state.remote, &state.identity, hello).await
        }
        Ok(ClientMessage::PairRequest {
            protocol_version,
            code,
            client_key,
            client_name,
        }) => {
            let request = PairRequest {
                protocol_version,
                code: code.as_str().to_owned(),
                client_key,
                client_name,
            };
            auth_device::pair(sender, &state.remote, &state.identity, request).await;
            None
        }
        Ok(_) => {
            let _ = reject(sender, ErrorCode::BadRequest, "first frame must be hello").await;
            None
        }
        Err(err) => {
            let _ = reject(
                sender,
                ErrorCode::BadRequest,
                &format!("invalid hello json: {err}"),
            )
            .await;
            None
        }
    }
}
