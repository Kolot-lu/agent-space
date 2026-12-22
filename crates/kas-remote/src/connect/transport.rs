//! How the sidecar reaches a daemon: a small port implemented per transport.

use kas_protocol::{ConnectPath, Transport};
use std::any::Any;

/// Failure to open a transport. The text is safe to show.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct TransportError(pub String);

/// An open path to a daemon's `/ui` WebSocket.
///
/// Dropping it tears the path down (kills an ssh forward, for example).
pub struct OpenedTransport {
    url: String,
    path: ConnectPath,
    _guard: Box<dyn Any + Send + Sync>,
}

impl OpenedTransport {
    /// `url` is the full `ws(s)://…/ui` address; `guard` is dropped when the path closes.
    pub fn new(url: String, path: ConnectPath, guard: impl Any + Send + Sync) -> Self {
        Self {
            url,
            path,
            _guard: Box::new(guard),
        }
    }

    /// The `/ui` WebSocket address to dial.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The path kind for status reports.
    #[must_use]
    pub const fn path(&self) -> ConnectPath {
        self.path
    }
}

/// Opens transports. `kas-daemon` adds the ssh forward on top of [`crate::DirectOpener`].
#[async_trait::async_trait]
pub trait TransportOpener: Send + Sync {
    /// Opens `transport`, returning where to dial.
    ///
    /// # Errors
    /// [`TransportError`] with a message the UI may show.
    async fn open(&self, transport: &Transport) -> Result<OpenedTransport, TransportError>;
}
