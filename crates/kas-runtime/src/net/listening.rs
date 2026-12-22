//! [`ListeningPorts`] over the `listeners` crate (no root, own-user processes).

use crate::RuntimeError;
use kas_app::{AppResult, ListeningPorts, ListeningSocket};
use kas_domain::BindScope;
use listeners::{Protocol, SocketState};

/// Lists TCP sockets in the `LISTEN` state through the operating system's own tables.
#[derive(Debug, Default, Clone, Copy)]
pub struct OsListeningPorts;

impl OsListeningPorts {
    /// Builds the adapter.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl ListeningPorts for OsListeningPorts {
    fn listening(&self) -> AppResult<Vec<ListeningSocket>> {
        let all = listeners::get_all()
            .map_err(|err| RuntimeError::message(format!("list listening sockets: {err}")))?;
        let mut sockets: Vec<ListeningSocket> = all
            .into_iter()
            .filter(|item| item.protocol == Protocol::TCP && item.state == SocketState::Listen)
            .map(|item| ListeningSocket {
                pid: item.process.pid,
                port: item.socket.port(),
                bind: if item.socket.ip().is_loopback() {
                    BindScope::Loopback
                } else {
                    BindScope::Any
                },
            })
            .collect();
        sockets.sort_by_key(|socket| (socket.port, socket.pid));
        Ok(sockets)
    }
}
