//! A scripted daemon: signed handshake, pairing, pings and request echo.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use futures_util::{SinkExt, StreamExt};
use kas_domain::{ClientKey, server_message};
use kas_protocol::{
    ApiError, ClientMessage, CommandOutput, DevicePermission, ErrorCode, Event, Outcome, ProjectId,
    ServerMessage,
};
use kas_remote::DeviceKeys;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};

pub(crate) const GOOD_CODE: &str = "ABCDE-FGHJK";

#[derive(Clone, Copy)]
pub(crate) enum Behaviour {
    Normal,
    VersionMismatch,
    /// A device that may only read.
    ViewOnly,
    /// Another protocol; the device is authenticated and gets a maintenance session.
    Maintenance(DevicePermission),
    /// Another protocol; the device's proof is refused.
    MismatchUnauthorized,
}

pub(crate) struct FakeDaemon {
    pub(crate) addr: SocketAddr,
    pub(crate) key: ClientKey,
    /// Text frames received after the handshake.
    pub(crate) received: Arc<Mutex<Vec<String>>>,
}

impl FakeDaemon {
    pub(crate) fn url(&self) -> String {
        format!("ws://{}", self.addr)
    }
}

pub(crate) async fn start(seed: u8, behaviour: Behaviour, pong_delay: Duration) -> FakeDaemon {
    let keys = Arc::new(DeviceKeys::from_seed(&[seed; 32]));
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let received = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&received);
    let key = keys.public_key();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let keys = Arc::clone(&keys);
            let log = Arc::clone(&log);
            tokio::spawn(async move {
                let mut target = String::new();
                let note = |request: &Request, response: Response| {
                    target = request.uri().to_string();
                    Ok(response)
                };
                if let Ok(ws) = tokio_tungstenite::accept_hdr_async(stream, note).await {
                    serve(ws, &target, &keys, behaviour, pong_delay, log).await;
                }
            });
        }
    });
    FakeDaemon {
        addr,
        key,
        received,
    }
}

pub(super) type Ws = tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>;

pub(super) async fn send(ws: &mut Ws, message: &ServerMessage) {
    let text = serde_json::to_string(message).expect("json");
    let _ = ws.send(Message::text(text)).await;
}

async fn next_client(ws: &mut Ws) -> Option<(String, ClientMessage)> {
    loop {
        match ws.next().await? {
            Ok(Message::Text(text)) => {
                let parsed = serde_json::from_str(text.as_str()).ok()?;
                return Some((text.as_str().to_owned(), parsed));
            }
            Ok(Message::Ping(payload)) => {
                let _ = ws.send(Message::Pong(payload)).await;
            }
            Ok(Message::Close(_)) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

fn rejected(code: ErrorCode, message: &str) -> ServerMessage {
    ServerMessage::Rejected {
        error: ApiError {
            code,
            message: message.into(),
        },
    }
}

async fn serve(
    mut ws: Ws,
    target: &str,
    keys: &DeviceKeys,
    behaviour: Behaviour,
    pong_delay: Duration,
    log: Arc<Mutex<Vec<String>>>,
) {
    let Some((_, first)) = next_client(&mut ws).await else {
        return;
    };
    match first {
        ClientMessage::PairRequest { code, .. } => {
            let reply = if code.as_str() == GOOD_CODE {
                ServerMessage::PairAccepted {
                    daemon_key: keys.public_key().to_b64(),
                    daemon_name: "fake".into(),
                    permission: DevicePermission::Full,
                }
            } else {
                rejected(ErrorCode::Unauthorized, "unauthorized")
            };
            send(&mut ws, &reply).await;
        }
        ClientMessage::DeviceHello {
            client_key,
            nonce_c,
            ..
        } => {
            if matches!(behaviour, Behaviour::VersionMismatch) {
                let text = "client protocol 1, server 2 (daemon 9.9.9)";
                send(&mut ws, &rejected(ErrorCode::VersionMismatch, text)).await;
                return;
            }
            if let Behaviour::Maintenance(permission) = behaviour {
                authenticate(&mut ws, keys, &client_key, &nonce_c).await;
                super::maintenance_fake::serve(&mut ws, permission, &log).await;
                return;
            }
            if matches!(behaviour, Behaviour::MismatchUnauthorized) {
                authenticate(&mut ws, keys, &client_key, &nonce_c).await;
                send(&mut ws, &rejected(ErrorCode::Unauthorized, "unauthorized")).await;
                return;
            }
            let permission = match behaviour {
                Behaviour::ViewOnly => DevicePermission::ViewOnly,
                _ => DevicePermission::Full,
            };
            handshake(&mut ws, keys, &client_key, &nonce_c, permission).await;
            if target.starts_with("/forward/") {
                log.lock().unwrap().push(format!("forward {target}"));
                echo(&mut ws).await;
            } else {
                session(&mut ws, pong_delay, &log).await;
            }
        }
        _ => {}
    }
}

async fn handshake(
    ws: &mut Ws,
    keys: &DeviceKeys,
    client_key: &str,
    nonce_c: &str,
    permission: DevicePermission,
) {
    authenticate(ws, keys, client_key, nonce_c).await;
    send(ws, &welcome_for(permission)).await;
}

/// Challenge and proof; the verdict frame is left to the caller.
pub(super) async fn authenticate(ws: &mut Ws, keys: &DeviceKeys, client_key: &str, nonce_c: &str) {
    let client = ClientKey::from_b64(client_key).expect("client key");
    let nonce_c: [u8; 32] = STANDARD.decode(nonce_c).unwrap().try_into().unwrap();
    let nonce_s = [7u8; 32];
    let sig = keys.sign(&server_message(&nonce_c, &client));
    send(
        ws,
        &ServerMessage::DeviceChallenge {
            daemon_key: keys.public_key().to_b64(),
            nonce_s: STANDARD.encode(nonce_s),
            sig_s: STANDARD.encode(sig),
        },
    )
    .await;
    let _proof = next_client(ws).await;
}

pub(crate) fn welcome() -> ServerMessage {
    welcome_for(DevicePermission::Full)
}

fn welcome_for(permission: DevicePermission) -> ServerMessage {
    ServerMessage::Welcome {
        protocol_version: 1,
        daemon_version: "fake-1".into(),
        build_id: Some("abc".into()),
        permission: Some(permission),
        started_by: None,
        started_at_ms: None,
    }
}

/// A forward: the status byte `Ok`, then every binary frame sent back.
async fn echo(ws: &mut Ws) {
    if ws.send(Message::Binary(vec![0].into())).await.is_err() {
        return;
    }
    while let Some(Ok(frame)) = ws.next().await {
        match frame {
            Message::Binary(_) => {
                if ws.send(frame).await.is_err() {
                    return;
                }
            }
            Message::Close(_) => return,
            _ => {}
        }
    }
}

/// Echoes each request as a response plus a pushed event; answers pings after `pong_delay`.
async fn session(ws: &mut Ws, pong_delay: Duration, log: &Mutex<Vec<String>>) {
    loop {
        match ws.next().await {
            Some(Ok(Message::Text(text))) => {
                log.lock().unwrap().push(text.as_str().to_owned());
                if let Ok(ClientMessage::Request { id, command }) =
                    serde_json::from_str(text.as_str())
                {
                    let output =
                        super::preview_fake::answer(&command).unwrap_or(CommandOutput::Done);
                    send(
                        ws,
                        &ServerMessage::Response {
                            id,
                            outcome: Outcome::Success { output },
                        },
                    )
                    .await;
                    let event = Event::ProjectDeleted {
                        id: ProjectId::new("p1"),
                    };
                    send(ws, &ServerMessage::Event { event }).await;
                }
            }
            Some(Ok(Message::Ping(payload))) => {
                tokio::time::sleep(pong_delay).await;
                let _ = ws.send(Message::Pong(payload)).await;
            }
            Some(Ok(Message::Close(_)) | Err(_)) | None => return,
            Some(Ok(_)) => {}
        }
    }
}
