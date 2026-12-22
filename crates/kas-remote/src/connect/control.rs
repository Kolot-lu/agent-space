//! The `/control` WebSocket: device management requests and status events.

use super::server::{ConnectState, check_hello};
use axum::extract::ws::{Message, WebSocket};
use kas_protocol::{
    ApiError, ControlClientMessage, ControlServerMessage, ErrorCode, PROTOCOL_VERSION,
};
use std::time::Duration;
use tokio::sync::{broadcast, mpsc};

const HELLO_TIMEOUT: Duration = Duration::from_secs(10);

async fn send(socket: &mut WebSocket, message: &ControlServerMessage) -> bool {
    match serde_json::to_string(message) {
        Ok(text) => socket.send(Message::Text(text.into())).await.is_ok(),
        Err(_) => false,
    }
}

async fn reject(socket: &mut WebSocket, code: ErrorCode, message: &str) {
    let error = ApiError {
        code,
        message: message.to_owned(),
    };
    send(socket, &ControlServerMessage::Rejected { error }).await;
}

/// Reads and checks the hello frame; sends `Welcome` or `Rejected`.
async fn authenticate(socket: &mut WebSocket, state: &ConnectState) -> bool {
    let first = tokio::time::timeout(HELLO_TIMEOUT, socket.recv()).await;
    let Ok(Some(Ok(Message::Text(text)))) = first else {
        return false;
    };
    let Ok(ControlClientMessage::Hello {
        protocol_version,
        token,
        client: _,
    }) = serde_json::from_str(text.as_str())
    else {
        reject(socket, ErrorCode::BadRequest, "first frame must be hello").await;
        return false;
    };
    if let Err(error) = check_hello(protocol_version, &token, &state.token) {
        send(socket, &ControlServerMessage::Rejected { error }).await;
        return false;
    }
    let welcome = ControlServerMessage::Welcome {
        protocol_version: PROTOCOL_VERSION,
        sidecar_version: env!("CARGO_PKG_VERSION").to_owned(),
    };
    send(socket, &welcome).await
}

pub(super) async fn serve(mut socket: WebSocket, state: ConnectState) {
    if !authenticate(&mut socket, &state).await {
        return;
    }
    let mut events = state.registry.board().subscribe();
    let mut closing = state.closing.clone();
    let (out, mut replies) = mpsc::unbounded_channel::<ControlServerMessage>();
    loop {
        tokio::select! {
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Text(text))) => spawn_request(&state, &out, text.as_str()),
                Some(Ok(Message::Close(_) | Message::Binary(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
            Some(reply) = replies.recv() => {
                if !send(&mut socket, &reply).await {
                    break;
                }
            }
            event = events.recv() => match event {
                Ok(event) => {
                    if !send(&mut socket, &ControlServerMessage::Event { event }).await {
                        break;
                    }
                }
                // Missed events are recoverable with DeviceStatusNow.
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => break,
            },
            _ = closing.changed() => break,
        }
    }
}

fn spawn_request(
    state: &ConnectState,
    out: &mpsc::UnboundedSender<ControlServerMessage>,
    text: &str,
) {
    let Ok(ControlClientMessage::Request { id, request }) = serde_json::from_str(text) else {
        return;
    };
    let registry = std::sync::Arc::clone(&state.registry);
    let out = out.clone();
    tokio::spawn(async move {
        let outcome = registry.handle(request).await;
        let _ = out.send(ControlServerMessage::Response { id, outcome });
    });
}
