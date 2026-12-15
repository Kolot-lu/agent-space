//! Top-level client and server websocket frames.

use crate::command::Command;
use crate::error::ApiError;
use crate::event::Event;
use crate::ids::RequestId;
use crate::output::CommandOutput;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Frame sent from the UI to the daemon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    /// First frame after connect; authenticates and negotiates version.
    Hello {
        /// Protocol version the client speaks.
        protocol_version: u32,
        /// Auth token required for the local UI socket.
        token: String,
        /// Client identifier string (app name/version).
        client: String,
    },
    /// Correlated command request after a successful hello.
    Request {
        /// Client-chosen id unique per connection.
        id: RequestId,
        /// Command to execute.
        command: Command,
    },
}

/// Frame sent from the daemon to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    /// Handshake succeeded.
    Welcome {
        /// Protocol version the daemon speaks.
        protocol_version: u32,
        /// Daemon package version string (`CARGO_PKG_VERSION`).
        daemon_version: String,
        /// Compile-time build identity (git hash or fallback). Absent on older daemons.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        build_id: Option<String>,
    },
    /// Handshake failed; connection will close.
    Rejected {
        /// Rejection error.
        error: ApiError,
    },
    /// Correlated response to a request.
    Response {
        /// Request id being answered.
        id: RequestId,
        /// Success or failure payload.
        outcome: Outcome,
    },
    /// Push event for authenticated connections.
    Event {
        /// Pushed event.
        event: Event,
    },
}

/// Result of a request, tagged with `status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "status", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum Outcome {
    /// Command succeeded.
    Success {
        /// Command-specific output.
        output: CommandOutput,
    },
    /// Command failed.
    Failure {
        /// Failure error.
        error: ApiError,
    },
}
