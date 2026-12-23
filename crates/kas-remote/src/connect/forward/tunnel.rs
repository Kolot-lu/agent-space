//! The port a transport implements to forward device ports, and the shared way to do it with
//! one tunnel per local connection.

use super::bind::bind_local;
use crate::DeviceKeys;
use kas_domain::ClientKey;
use kas_protocol::{ApiError, ErrorCode, ForwardStatus};
use std::any::Any;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

/// A byte pipe to a device port, open once the daemon accepted it.
pub trait Duplex: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Duplex for T {}

/// One tunnel to a device port.
pub type Tunnel = Box<dyn Duplex>;

/// Why a forward could not be opened or served.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ForwardError {
    /// The daemon answered with something other than `Ok`.
    #[error("{}", .0.reason())]
    Refused(ForwardStatus),
    /// The device could not be reached.
    #[error("{0}")]
    Unreachable(String),
    /// The wanted local port cannot be used.
    #[error("{0}")]
    LocalPort(String),
    /// This kind of connection cannot forward.
    #[error("{0}")]
    Unsupported(String),
}

impl ForwardError {
    pub(crate) fn api(&self) -> ApiError {
        let code = match self {
            Self::Refused(ForwardStatus::NotListed) => ErrorCode::NotFound,
            Self::Refused(ForwardStatus::Refused) => ErrorCode::Forbidden,
            Self::Refused(_) | Self::Unreachable(_) | Self::Unsupported(_) => {
                ErrorCode::ProviderUnavailable
            }
            Self::LocalPort(_) => ErrorCode::AlreadyExists,
        };
        ApiError {
            code,
            message: self.to_string(),
        }
    }
}

/// What a forward needs to prove who the laptop is to the device.
#[derive(Clone)]
pub struct ForwardAuth {
    /// This laptop's keys.
    pub keys: Arc<DeviceKeys>,
    /// The key the device is pinned to.
    pub pinned: ClientKey,
}

/// A request to forward `port` of a device.
pub struct ForwardRequest {
    /// Port on the device's loopback.
    pub port: u16,
    /// Wanted local port. `None` means the same as `port` when free, else an ephemeral one.
    pub local_port: Option<u16>,
    /// Local ports that must never be used (the daemon and sidecar ports).
    pub avoid: Vec<u16>,
    /// Credentials for the device.
    pub auth: ForwardAuth,
}

/// A forward that is open until this value is dropped.
pub struct OpenedForward {
    /// The loopback port on this laptop.
    pub local_port: u16,
    _guard: Box<dyn Any + Send + Sync>,
}

impl OpenedForward {
    /// A forward on `local_port` that closes when `guard` is dropped.
    pub fn new(local_port: u16, guard: impl Any + Send + Sync) -> Self {
        Self {
            local_port,
            _guard: Box::new(guard),
        }
    }
}

/// How a connection to a device opens forwards.
#[async_trait::async_trait]
pub trait ForwardTransport: Send + Sync {
    /// Opens the forward and checks with the device that it may be used.
    ///
    /// # Errors
    /// [`ForwardError`] with a reason safe to show.
    async fn open(&self, request: ForwardRequest) -> Result<OpenedForward, ForwardError>;
}

/// Dials one tunnel to a device port.
#[async_trait::async_trait]
pub(crate) trait TunnelDial: Send + Sync {
    /// `first` marks the first stream of a new forward, which the device audits.
    async fn dial(
        &self,
        auth: &ForwardAuth,
        port: u16,
        first: bool,
    ) -> Result<Tunnel, ForwardError>;
}

/// Forwards through a [`TunnelDial`]: a loopback listener, one tunnel per accepted connection.
pub(crate) struct TunnelForwards<D>(Arc<D>);

impl<D: TunnelDial + 'static> TunnelForwards<D> {
    pub(crate) fn new(dial: D) -> Self {
        Self(Arc::new(dial))
    }
}

#[async_trait::async_trait]
impl<D: TunnelDial + 'static> ForwardTransport for TunnelForwards<D> {
    async fn open(&self, request: ForwardRequest) -> Result<OpenedForward, ForwardError> {
        // The first tunnel is the device's check and its one audit row; it is not kept.
        drop(self.0.dial(&request.auth, request.port, true).await?);
        let listener = bind_local(request.local_port, request.port, &request.avoid).await?;
        let local_port = listener
            .local_addr()
            .map_err(|err| ForwardError::LocalPort(err.to_string()))?
            .port();
        let task = tokio::spawn(accept(listener, Arc::clone(&self.0), request));
        Ok(OpenedForward::new(local_port, Abort(task)))
    }
}

async fn accept<D: TunnelDial + 'static>(
    listener: TcpListener,
    dial: Arc<D>,
    request: ForwardRequest,
) {
    let (port, auth) = (request.port, Arc::new(request.auth));
    while let Ok((mut local, _)) = listener.accept().await {
        let (dial, auth) = (Arc::clone(&dial), Arc::clone(&auth));
        tokio::spawn(async move {
            if let Ok(mut tunnel) = dial.dial(&auth, port, false).await {
                let _ = tokio::io::copy_bidirectional(&mut local, &mut tunnel).await;
            }
        });
    }
}

/// Stops the accept loop when dropped. Connections already open run to their end.
struct Abort(JoinHandle<()>);

impl Drop for Abort {
    fn drop(&mut self) {
        self.0.abort();
    }
}
