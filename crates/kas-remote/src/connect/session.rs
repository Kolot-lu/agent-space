//! Client side of the daemon's `/ui` frames: pairing, the signed handshake, pings, one request.

use super::error::LinkError;
use crate::{ClientHandshake, DeviceKeys, HandshakeError};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use futures_util::{SinkExt, StreamExt};
use kas_domain::ClientKey;
use kas_protocol::{
    ApiError, ClientMessage, Command, DevicePermission, ErrorCode, Outcome, PROTOCOL_VERSION,
    RequestId, SensitiveString, ServerMessage,
};
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

/// A WebSocket to a daemon's `/ui`.
pub(crate) type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const STEP_TIMEOUT: Duration = Duration::from_secs(10);
const CLIENT: &str = concat!("kas-sidecar/", env!("CARGO_PKG_VERSION"));

/// A session that passed the device handshake.
pub(crate) struct DeviceConn {
    pub(crate) ws: Ws,
    /// The daemon's `Welcome` frame exactly as received.
    pub(crate) welcome_text: String,
    /// What the device allows this laptop; `None` when the daemon did not say.
    pub(crate) permission: Option<DevicePermission>,
}

/// What a successful pairing returned.
pub(crate) struct Paired {
    pub(crate) daemon_key: ClientKey,
    pub(crate) daemon_name: String,
    pub(crate) permission: DevicePermission,
}

/// Selects the TLS crypto provider for `wss://` links.
///
/// The dependency tree enables two providers, so rustls cannot pick one by itself and would
/// panic on the first handshake. An already installed provider is left alone.
pub(crate) fn install_tls_provider() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

pub(crate) async fn dial(url: &str) -> Result<Ws, LinkError> {
    let connect = tokio::time::timeout(STEP_TIMEOUT, connect_async(url));
    match connect.await {
        Ok(Ok((ws, _))) => Ok(ws),
        Ok(Err(err)) => Err(LinkError::Transport(format!("cannot connect: {err}"))),
        Err(_) => Err(LinkError::Transport("connecting timed out".into())),
    }
}

/// Reads the next text frame as `(raw, parsed)`, answering pings on the way.
pub(crate) async fn recv(ws: &mut Ws) -> Result<(String, ServerMessage), LinkError> {
    let next = async {
        loop {
            if let Message::Text(text) = next_frame(ws).await? {
                let parsed = serde_json::from_str(text.as_str())
                    .map_err(|err| LinkError::Protocol(err.to_string()))?;
                return Ok((text.as_str().to_owned(), parsed));
            }
        }
    };
    tokio::time::timeout(STEP_TIMEOUT, next)
        .await
        .map_err(|_| LinkError::Transport("the daemon did not answer in time".into()))?
}

/// Next frame; pings are answered on the way, a close or error is [`LinkError::Closed`].
pub(crate) async fn next_frame(ws: &mut Ws) -> Result<Message, LinkError> {
    loop {
        match ws.next().await {
            Some(Ok(Message::Ping(payload))) => pong(ws, payload).await?,
            Some(Ok(Message::Close(_)) | Err(_)) | None => return Err(LinkError::Closed),
            Some(Ok(frame)) => return Ok(frame),
        }
    }
}

async fn pong(
    ws: &mut Ws,
    payload: tokio_tungstenite::tungstenite::Bytes,
) -> Result<(), LinkError> {
    ws.send(Message::Pong(payload))
        .await
        .map_err(|_| LinkError::Closed)
}

pub(crate) async fn send(ws: &mut Ws, message: &ClientMessage) -> Result<(), LinkError> {
    let text =
        serde_json::to_string(message).map_err(|err| LinkError::Protocol(err.to_string()))?;
    ws.send(Message::text(text))
        .await
        .map_err(|_| LinkError::Closed)
}

pub(crate) fn rejected(error: &ApiError) -> LinkError {
    match error.code {
        ErrorCode::Unauthorized => LinkError::Unauthorized,
        ErrorCode::RateLimited => LinkError::RateLimited,
        ErrorCode::VersionMismatch => LinkError::Incompatible {
            daemon_version: daemon_version_of(&error.message),
        },
        _ => LinkError::Protocol(error.message.clone()),
    }
}

/// Extracts `X` from `... (daemon X)`.
fn daemon_version_of(message: &str) -> Option<String> {
    let rest = message.split("(daemon ").nth(1)?;
    Some(rest.split(')').next()?.trim().to_owned())
}

fn decode<const N: usize>(text: &str) -> Result<[u8; N], LinkError> {
    STANDARD
        .decode(text)
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(|| LinkError::Protocol("malformed key material".into()))
}

/// Redeems a pairing code over a fresh connection.
pub(crate) async fn pair(
    url: &str,
    keys: &DeviceKeys,
    code: &str,
    client_name: &str,
) -> Result<Paired, LinkError> {
    let mut ws = dial(url).await?;
    send(
        &mut ws,
        &ClientMessage::PairRequest {
            protocol_version: PROTOCOL_VERSION,
            code: SensitiveString::new(code),
            client_key: keys.public_key().to_b64(),
            client_name: client_name.to_owned(),
        },
    )
    .await?;
    match recv(&mut ws).await?.1 {
        ServerMessage::PairAccepted {
            daemon_key,
            daemon_name,
            permission,
        } => Ok(Paired {
            daemon_key: ClientKey::from_bytes(decode(&daemon_key)?),
            daemon_name,
            permission,
        }),
        ServerMessage::Rejected { error } => Err(rejected(&error)),
        _ => Err(LinkError::Protocol("expected a pairing answer".into())),
    }
}

/// Runs the signed handshake against the daemon whose key is `pinned`.
pub(crate) async fn open_device(
    url: &str,
    keys: &DeviceKeys,
    pinned: ClientKey,
) -> Result<DeviceConn, LinkError> {
    let mut ws = prove(url, keys, pinned).await?;
    match recv(&mut ws).await? {
        (welcome_text, ServerMessage::Welcome { permission, .. }) => Ok(DeviceConn {
            ws,
            welcome_text,
            permission,
        }),
        (_, ServerMessage::Rejected { error }) => Err(rejected(&error)),
        _ => Err(LinkError::Protocol("expected a welcome".into())),
    }
}

/// Dials `url` and sends the signed proof; the daemon's verdict is the next frame.
pub(crate) async fn prove(
    url: &str,
    keys: &DeviceKeys,
    pinned: ClientKey,
) -> Result<Ws, LinkError> {
    let mut ws = dial(url).await?;
    let attempt = ClientHandshake::new(keys, pinned)
        .map_err(|_| LinkError::Protocol("system random source failed".into()))?;
    send(
        &mut ws,
        &ClientMessage::DeviceHello {
            protocol_version: PROTOCOL_VERSION,
            client_key: attempt.client_key().to_b64(),
            nonce_c: STANDARD.encode(attempt.nonce_c()),
            client: CLIENT.to_owned(),
        },
    )
    .await?;
    let (daemon_key, nonce_s, sig_s) = match recv(&mut ws).await?.1 {
        ServerMessage::DeviceChallenge {
            daemon_key,
            nonce_s,
            sig_s,
        } => (daemon_key, nonce_s, sig_s),
        ServerMessage::Rejected { error } => return Err(rejected(&error)),
        _ => return Err(LinkError::Protocol("expected a challenge".into())),
    };
    let daemon = ClientKey::from_bytes(decode(&daemon_key)?);
    let proof = attempt
        .prove(&daemon, &decode(&nonce_s)?, &decode(&sig_s)?)
        .map_err(|err| match err {
            HandshakeError::WrongDaemon | HandshakeError::BadSignature => LinkError::WrongDaemon,
        })?;
    send(
        &mut ws,
        &ClientMessage::DeviceProof {
            sig_c: STANDARD.encode(proof),
        },
    )
    .await?;
    Ok(ws)
}

/// One WebSocket ping; returns the round trip in milliseconds.
///
/// Other frames (the daemon pushes events to every session) are drained while waiting.
pub(crate) async fn ping(ws: &mut Ws, sequence: u64, wait: Duration) -> Result<u32, LinkError> {
    let payload = sequence.to_be_bytes().to_vec();
    let started = Instant::now();
    ws.send(Message::Ping(payload.clone().into()))
        .await
        .map_err(|_| LinkError::Closed)?;
    let answer = async {
        loop {
            if let Message::Pong(echo) = next_frame(ws).await?
                && echo.as_ref() == payload.as_slice()
            {
                return Ok::<(), LinkError>(());
            }
        }
    };
    tokio::time::timeout(wait, answer)
        .await
        .map_err(|_| LinkError::Transport("the daemon stopped answering pings".into()))??;
    Ok(u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX))
}

/// Sends one command on an authenticated session and waits for its outcome.
pub(crate) async fn request(ws: &mut Ws, command: Command) -> Result<Outcome, LinkError> {
    let id = RequestId(1);
    send(ws, &ClientMessage::Request { id, command }).await?;
    loop {
        if let (
            _,
            ServerMessage::Response {
                id: answered,
                outcome,
            },
        ) = recv(ws).await?
            && answered == id
        {
            return Ok(outcome);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daemon_version_is_read_from_the_mismatch_text() {
        let text = "client protocol 2, server 1 (daemon 0.4.1)";
        assert_eq!(daemon_version_of(text).as_deref(), Some("0.4.1"));
        assert_eq!(daemon_version_of("no version here"), None);
    }

    #[test]
    fn rejections_map_to_link_errors() {
        let error = |code| ApiError {
            code,
            message: "x".into(),
        };
        assert_eq!(
            rejected(&error(ErrorCode::Unauthorized)),
            LinkError::Unauthorized
        );
        assert_eq!(
            rejected(&error(ErrorCode::RateLimited)),
            LinkError::RateLimited
        );
        assert!(matches!(
            rejected(&error(ErrorCode::VersionMismatch)),
            LinkError::Incompatible { .. }
        ));
    }
}
