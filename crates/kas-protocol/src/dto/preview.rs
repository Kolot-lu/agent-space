//! Preview DTOs on the wire.

use crate::ids::{AgentId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Which interfaces a detected server accepts connections on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BindScopeDto {
    /// Loopback only.
    Loopback,
    /// Any interface.
    Any,
}

/// What a detected server is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ServerKindDto {
    /// A web UI dev server.
    Frontend,
    /// An API or application backend.
    Backend,
    /// A static file server.
    Static,
    /// A database: no "open" link, never forwarded.
    Database,
    /// Anything else.
    Other,
}

/// Whether a detected server is still listening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ServerStateDto {
    /// Seen on the latest scan.
    Up,
    /// Gone; kept for ten minutes.
    Stopped,
}

/// One TCP server an agent's processes opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PreviewServerDto {
    /// Agent that owns the server.
    pub agent: AgentId,
    /// Listening port.
    pub port: u16,
    /// Interfaces the socket accepts connections on.
    pub bind: BindScopeDto,
    /// What the server is for.
    pub kind: ServerKindDto,
    /// Human label such as `frontend dev server`.
    pub label: String,
    /// First three arguments of the owning process. Never the environment.
    pub command: String,
    /// Owning process id.
    pub pid: u32,
    /// Up or Stopped.
    pub state: ServerStateDto,
    /// Another agent matches the same listener.
    pub shared: bool,
    /// When the server was first seen.
    pub since: UnixMillis,
    /// When the server was last seen listening.
    pub last_seen: UnixMillis,
}
