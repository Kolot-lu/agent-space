//! How the sidecar reaches a daemon: a small port implemented per transport.

use super::direct::ui_url;
use super::forward::ForwardTransport;
use super::iroh_target::IrohTarget;
use kas_protocol::{ConnectPath, Transport};
use std::any::Any;
use std::sync::Arc;
use tokio::sync::watch;

/// Failure to open a transport. The text is safe to show.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct TransportError(pub String);

/// An open path to a daemon's `/ui` WebSocket.
///
/// Dropping it tears the path down (kills an ssh forward, for example).
pub struct OpenedTransport {
    url: String,
    path: PathSource,
    forwarder: Option<Arc<dyn ForwardTransport>>,
    _guard: Box<dyn Any + Send + Sync>,
}

/// A path that never changes, or one that follows the transport (iroh moves between relay and
/// direct while a link is up).
enum PathSource {
    Fixed(ConnectPath),
    Live(watch::Receiver<ConnectPath>),
}

impl OpenedTransport {
    /// `url` is the full `ws(s)://…/ui` address; `guard` is dropped when the path closes.
    pub fn new(url: String, path: ConnectPath, guard: impl Any + Send + Sync) -> Self {
        Self {
            url,
            path: PathSource::Fixed(path),
            forwarder: None,
            _guard: Box::new(guard),
        }
    }

    /// Like [`Self::new`] for a path that can change; the link reports every change.
    pub fn live(
        url: String,
        path: watch::Receiver<ConnectPath>,
        guard: impl Any + Send + Sync,
    ) -> Self {
        Self {
            url,
            path: PathSource::Live(path),
            forwarder: None,
            _guard: Box::new(guard),
        }
    }

    /// Lets the link forward device ports through `forwarder`. A transport that cannot (ssh
    /// for now) leaves it unset.
    #[must_use]
    pub fn with_forwarder(mut self, forwarder: Arc<dyn ForwardTransport>) -> Self {
        self.forwarder = Some(forwarder);
        self
    }

    /// How this transport forwards device ports, when it can.
    pub(crate) fn forwarder(&self) -> Option<Arc<dyn ForwardTransport>> {
        self.forwarder.clone()
    }

    /// The `/ui` WebSocket address to dial.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The path kind for status reports.
    #[must_use]
    pub fn path(&self) -> ConnectPath {
        match &self.path {
            PathSource::Fixed(path) => *path,
            PathSource::Live(path) => *path.borrow(),
        }
    }

    /// Completes when the path changes; never for a fixed path or once the transport is gone.
    pub(crate) async fn path_changed(&mut self) {
        if let PathSource::Live(path) = &mut self.path
            && path.changed().await.is_ok()
        {
            return;
        }
        std::future::pending::<()>().await;
    }
}

/// Checks a transport the user typed before anything is opened.
///
/// # Errors
/// [`TransportError`] with the reason, safe to show.
pub(crate) fn check_transport(transport: &Transport) -> Result<(), TransportError> {
    match transport {
        Transport::Direct { url } => ui_url(url).map(drop),
        Transport::Iroh { .. } => IrohTarget::parse(transport).map(drop),
        Transport::Ssh { .. } => Ok(()),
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
