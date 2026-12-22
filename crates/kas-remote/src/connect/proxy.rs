//! `/devices/<id>/ui`: terminates the app's connection and relays frames to the device's daemon.

use super::server::{ConnectState, check_hello};
use super::session::{DeviceConn, Ws, open_device};
use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use kas_domain::ClientKey;
use kas_protocol::{ApiError, ClientMessage, ErrorCode, ServerMessage};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as Upstream;

const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
const TRANSPORT_WAIT: Duration = Duration::from_secs(10);

async fn reject(socket: &mut WebSocket, error: ApiError) {
    if let Ok(text) = serde_json::to_string(&ServerMessage::Rejected { error }) {
        let _ = socket.send(Message::Text(text.into())).await;
    }
}

fn error(code: ErrorCode, message: &str) -> ApiError {
    ApiError {
        code,
        message: message.to_owned(),
    }
}

pub(super) async fn serve(mut socket: WebSocket, device: String, state: ConnectState) {
    let Some(conn) = connect(&mut socket, &device, &state).await else {
        return;
    };
    let welcome = Message::Text(conn.welcome_text.as_str().into());
    if socket.send(welcome).await.is_err() {
        return;
    }
    relay(socket, conn.ws, state.closing.clone()).await;
}

/// Authenticates the app, then opens the device session. `None` after a rejection was sent.
async fn connect(socket: &mut WebSocket, device: &str, state: &ConnectState) -> Option<DeviceConn> {
    let first = tokio::time::timeout(HELLO_TIMEOUT, socket.recv()).await;
    let Ok(Some(Ok(Message::Text(text)))) = first else {
        return None;
    };
    let Ok(ClientMessage::Hello {
        protocol_version,
        token,
        client: _,
    }) = serde_json::from_str(text.as_str())
    else {
        reject(
            socket,
            error(ErrorCode::BadRequest, "first frame must be hello"),
        )
        .await;
        return None;
    };
    if let Err(refusal) = check_hello(protocol_version, &token, &state.token) {
        reject(socket, refusal).await;
        return None;
    }
    let Some(record) = state.registry.record(device) else {
        reject(socket, error(ErrorCode::NotFound, "no such device")).await;
        return None;
    };
    let Some(url) = state.registry.dial_url(device, TRANSPORT_WAIT).await else {
        let message = "the device is not reachable right now";
        reject(socket, error(ErrorCode::ProviderUnavailable, message)).await;
        return None;
    };
    let Ok(pinned) = ClientKey::from_b64(&record.daemon_key) else {
        reject(
            socket,
            error(ErrorCode::Unauthorized, "the pinned key is damaged"),
        )
        .await;
        return None;
    };
    match open_device(&url, state.registry.keys(), pinned).await {
        Ok(conn) => Some(conn),
        Err(err) => {
            reject(socket, err.api()).await;
            None
        }
    }
}

/// Forwards `Request` frames up and everything else down, byte for byte.
async fn relay(
    mut app: WebSocket,
    mut daemon: Ws,
    mut closing: tokio::sync::watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            frame = app.recv() => if !to_daemon(frame, &mut daemon).await {
                break;
            },
            frame = daemon.next() => if !to_app(frame, &mut app).await {
                break;
            },
            _ = closing.changed() => break,
        }
    }
    let _ = daemon.close(None).await;
    let _ = app.send(Message::Close(None)).await;
}

/// Passes one frame from the app up. `false` ends the relay.
async fn to_daemon(frame: Option<Result<Message, axum::Error>>, daemon: &mut Ws) -> bool {
    match frame {
        // Only requests go up; a second hello or device frame is not the app's to send.
        Some(Ok(Message::Text(text))) => {
            let is_request = matches!(
                serde_json::from_str(text.as_str()),
                Ok(ClientMessage::Request { .. })
            );
            !is_request || daemon.send(Upstream::text(text.as_str())).await.is_ok()
        }
        Some(Ok(Message::Close(_)) | Err(_)) | None => false,
        Some(Ok(_)) => true,
    }
}

/// Passes one frame from the daemon down. `false` ends the relay.
async fn to_app(
    frame: Option<Result<Upstream, tokio_tungstenite::tungstenite::Error>>,
    app: &mut WebSocket,
) -> bool {
    match frame {
        Some(Ok(Upstream::Text(text))) => {
            app.send(Message::Text(text.as_str().into())).await.is_ok()
        }
        Some(Ok(Upstream::Close(_)) | Err(_)) | None => false,
        Some(Ok(_)) => true,
    }
}
