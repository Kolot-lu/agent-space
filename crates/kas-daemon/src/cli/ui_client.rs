//! Minimal UI WebSocket client for one-shot CLI commands.

use futures_util::{SinkExt, StreamExt};
use kas_protocol::{
    ClientMessage, Command, CommandOutput, ErrorCode, Outcome, PROTOCOL_VERSION, RequestId,
    ServerMessage,
};
use std::fmt;
use std::net::SocketAddr;
use std::time::Duration;
use tokio_tungstenite::{connect_async, tungstenite::Message};

const CLIENT_NAME: &str = "kas-cli";
const REQUEST_ID: RequestId = RequestId(1);
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(60);

type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// Failure talking to the daemon over `/ui`.
#[derive(Debug)]
pub(crate) enum UiClientError {
    /// TCP / WebSocket connect failed.
    Unreachable { url: String, detail: String },
    /// Hello was rejected (wrong token or protocol).
    Auth(String),
    /// Handshake, codec, or response failed.
    Protocol(String),
    /// The daemon answered the command with an error.
    Refused { code: ErrorCode, message: String },
}

impl fmt::Display for UiClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable { url, detail } => {
                write!(f, "daemon unreachable at {url}: {detail}")
            }
            Self::Auth(msg) => write!(f, "authentication failed: {msg}"),
            Self::Protocol(msg) => write!(f, "{msg}"),
            Self::Refused { code, message } => write!(f, "command failed: {message} ({code:?})"),
        }
    }
}

impl std::error::Error for UiClientError {}

/// Connects to `ws://{bind}/ui`, authenticates, runs one command, returns its output.
pub(crate) async fn request_once(
    bind: SocketAddr,
    token: &str,
    command: Command,
) -> Result<CommandOutput, UiClientError> {
    let url = format!("ws://{bind}/ui");
    let (mut ws, _) = connect_async(&url)
        .await
        .map_err(|err| UiClientError::Unreachable {
            url: url.clone(),
            detail: err.to_string(),
        })?;
    send(
        &mut ws,
        &ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            token: token.to_owned(),
            client: CLIENT_NAME.into(),
        },
    )
    .await?;
    match recv_timeout(&mut ws, HELLO_TIMEOUT).await? {
        ServerMessage::Welcome { .. } => {}
        ServerMessage::Rejected { error } => {
            return Err(UiClientError::Auth(error.message));
        }
        other => {
            return Err(UiClientError::Protocol(format!(
                "expected welcome, got {other:?}"
            )));
        }
    }
    send(
        &mut ws,
        &ClientMessage::Request {
            id: REQUEST_ID,
            command,
        },
    )
    .await?;
    let output = wait_response(&mut ws, REQUEST_ID).await?;
    let _ = ws.close(None).await;
    Ok(output)
}

async fn send(ws: &mut WsStream, message: &ClientMessage) -> Result<(), UiClientError> {
    let payload = serde_json::to_string(message)
        .map_err(|err| UiClientError::Protocol(format!("encode: {err}")))?;
    ws.send(Message::Text(payload.into()))
        .await
        .map_err(|err| UiClientError::Protocol(format!("send: {err}")))?;
    Ok(())
}

async fn wait_response(
    ws: &mut WsStream,
    request_id: RequestId,
) -> Result<CommandOutput, UiClientError> {
    loop {
        match recv_timeout(ws, RESPONSE_TIMEOUT).await? {
            ServerMessage::Response { id, outcome } if id == request_id => match outcome {
                Outcome::Success { output } => return Ok(output),
                Outcome::Failure { error } => {
                    return Err(UiClientError::Refused {
                        code: error.code,
                        message: error.message,
                    });
                }
            },
            ServerMessage::Event { .. } => {}
            other => {
                return Err(UiClientError::Protocol(format!(
                    "unexpected frame while waiting for response: {other:?}"
                )));
            }
        }
    }
}

async fn recv_timeout(
    ws: &mut WsStream,
    timeout: Duration,
) -> Result<ServerMessage, UiClientError> {
    tokio::time::timeout(timeout, recv(ws))
        .await
        .map_err(|_| UiClientError::Protocol("timed out waiting for daemon".into()))?
}

async fn recv(ws: &mut WsStream) -> Result<ServerMessage, UiClientError> {
    loop {
        let Some(frame) = ws.next().await else {
            return Err(UiClientError::Protocol("connection closed".into()));
        };
        let frame = frame.map_err(|err| UiClientError::Protocol(format!("recv: {err}")))?;
        match frame {
            Message::Text(text) => {
                return serde_json::from_str(&text)
                    .map_err(|err| UiClientError::Protocol(format!("decode: {err}")));
            }
            Message::Ping(payload) => {
                ws.send(Message::Pong(payload))
                    .await
                    .map_err(|err| UiClientError::Protocol(format!("pong: {err}")))?;
            }
            Message::Close(_) => {
                return Err(UiClientError::Protocol("connection closed".into()));
            }
            _ => {}
        }
    }
}
