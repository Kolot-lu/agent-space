//! `/devices/<id>/ui`: terminates the app's connection and relays frames to the device's daemon.

use super::maintenance::{self, Opened};
use super::server::{ConnectState, check_hello};
use super::session::Ws;
use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use kas_domain::ClientKey;
use kas_protocol::{ApiError, ClientMessage, ErrorCode, ServerMessage};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as Upstream;

const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
const TRANSPORT_WAIT: Duration = Duration::from_secs(10);

/// Sends the rejection, then a close frame so the app sees a clean end instead of a dropped stream.
async fn reject(socket: &mut WebSocket, error: ApiError) {
    if let Ok(text) = serde_json::to_string(&ServerMessage::Rejected { error })
        && socket.send(Message::Text(text.into())).await.is_ok()
    {
        let _ = socket.send(Message::Close(None)).await;
    }
}

fn error(code: ErrorCode, message: &str) -> ApiError {
    ApiError {
        code,
        message: message.to_owned(),
    }
}

pub(super) async fn serve(mut socket: WebSocket, device: String, state: ConnectState) {
    let (daemon, first, mode) = match connect(&mut socket, &device, &state).await {
        Some(Opened::Ready(conn)) => (conn.ws, vec![conn.welcome_text], Mode::Session),
        Some(Opened::Maintenance(m)) => (
            m.ws,
            vec![m.rejection_text, m.hello_text],
            Mode::Maintenance,
        ),
        None => return,
    };
    for text in first {
        if socket
            .send(Message::Text(text.as_str().into()))
            .await
            .is_err()
        {
            return;
        }
    }
    relay(socket, daemon, state.closing.clone(), mode).await;
}

/// What the relay lets through.
#[derive(Clone, Copy)]
enum Mode {
    /// Requests go up, everything else comes down.
    Session,
    /// Only the frozen maintenance frames pass; anything else ends the session.
    Maintenance,
}

/// Authenticates the app, then opens the device session. `None` after a rejection was sent.
async fn connect(socket: &mut WebSocket, device: &str, state: &ConnectState) -> Option<Opened> {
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
    match maintenance::open(&url, state.registry.keys(), pinned).await {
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
    mode: Mode,
) {
    loop {
        tokio::select! {
            frame = app.recv() => if !to_daemon(frame, &mut daemon, mode).await {
                break;
            },
            frame = daemon.next() => if !to_app(frame, &mut app, mode).await {
                break;
            },
            _ = closing.changed() => break,
        }
    }
    let _ = daemon.close(None).await;
    let _ = app.send(Message::Close(None)).await;
}

/// Passes one frame from the app up. `false` ends the relay.
async fn to_daemon(
    frame: Option<Result<Message, axum::Error>>,
    daemon: &mut Ws,
    mode: Mode,
) -> bool {
    match frame {
        // Only requests go up; a second hello or device frame is not the app's to send.
        Some(Ok(Message::Text(text))) => match mode {
            Mode::Session => {
                let is_request = matches!(
                    serde_json::from_str(text.as_str()),
                    Ok(ClientMessage::Request { .. })
                );
                !is_request || daemon.send(Upstream::text(text.as_str())).await.is_ok()
            }
            Mode::Maintenance => {
                maintenance::is_request(text.as_str())
                    && daemon.send(Upstream::text(text.as_str())).await.is_ok()
            }
        },
        Some(Ok(Message::Close(_)) | Err(_)) | None => false,
        Some(Ok(Message::Binary(_))) => !matches!(mode, Mode::Maintenance),
        Some(Ok(_)) => true,
    }
}

/// Passes one frame from the daemon down. `false` ends the relay.
async fn to_app(
    frame: Option<Result<Upstream, tokio_tungstenite::tungstenite::Error>>,
    app: &mut WebSocket,
    mode: Mode,
) -> bool {
    match frame {
        Some(Ok(Upstream::Text(text))) => {
            let allowed = matches!(mode, Mode::Session) || maintenance::is_reply(text.as_str());
            allowed && app.send(Message::Text(text.as_str().into())).await.is_ok()
        }
        Some(Ok(Upstream::Close(_)) | Err(_)) | None => false,
        Some(Ok(_)) => true,
    }
}
