//! Preview server values.

use kas_domain::{AgentId, BindScope, ServerKind};
use time::OffsetDateTime;

/// Whether a detected server is still listening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerState {
    /// Seen on the latest scan.
    Up,
    /// Gone; kept for a while so the UI can show it.
    Stopped,
}

/// One TCP server an agent's processes opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewServer {
    /// Agent that owns the server.
    pub agent: AgentId,
    /// Listening port.
    pub port: u16,
    /// Interfaces the socket accepts connections on.
    pub bind: BindScope,
    /// What the server is for.
    pub kind: ServerKind,
    /// Human label such as `frontend dev server`.
    pub label: String,
    /// First three arguments of the owning process, joined by spaces. Never the environment.
    pub command: String,
    /// Owning process id.
    pub pid: u32,
    /// Up or Stopped.
    pub state: ServerState,
    /// Another agent matches the same listener.
    pub shared: bool,
    /// When the server was first seen.
    pub since: OffsetDateTime,
    /// When the server was last seen listening.
    pub last_seen: OffsetDateTime,
}
