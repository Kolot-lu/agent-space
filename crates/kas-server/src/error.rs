//! Errors local to the UI WebSocket server.

use thiserror::Error;

/// Failures while serving or framing UI WebSocket traffic.
#[derive(Debug, Error)]
pub enum ServerError {
    /// JSON encode/decode of a protocol frame failed.
    #[error("protocol json error: {0}")]
    ProtocolJson(#[from] serde_json::Error),
    /// Underlying WebSocket transport failure.
    #[error("websocket error: {0}")]
    WebSocket(String),
}
