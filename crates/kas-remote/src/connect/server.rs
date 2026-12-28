//! The loopback listener, shared state and first-frame authentication.

use super::control;
use super::error::ConnectError;
use super::files::{CLIENT_KEY_FILE, TOKEN_FILE, load_or_create_token};
use super::link::LinkContext;
use super::proxy;
use super::registry::Registry;
use super::status::StatusBoard;
use super::store::DeviceStore;
use super::transport::TransportOpener;
use crate::DeviceKeys;
use axum::Router;
use axum::extract::Request;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{ConnectInfo, Path, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use kas_domain::ct_eq;
use kas_protocol::{ApiError, ErrorCode, PROTOCOL_VERSION};
use std::future::Future;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::watch;

/// Where the sidecar listens unless told otherwise.
pub const DEFAULT_LISTEN: SocketAddr =
    SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 7430);

/// The daemon's usual port; forwards never take it on the laptop.
const DAEMON_PORT: u16 = 7420;
const DEFAULT_PING_INTERVAL: Duration = Duration::from_secs(15);

/// Settings for [`Sidecar::bind`].
pub struct SidecarOptions {
    /// Laptop data dir for `devices.json`, `client.key` and `connect.token`.
    pub data_dir: PathBuf,
    /// Listen address; must be loopback.
    pub listen: SocketAddr,
    /// Opens transports (the daemon adds ssh on top of the direct one).
    pub opener: Arc<dyn TransportOpener>,
    /// Time between pings on each device link.
    pub ping_interval: Duration,
    /// Label this laptop gives itself when pairing.
    pub client_name: String,
}

impl SidecarOptions {
    /// Defaults: loopback port 7430, 15 s pings.
    #[must_use]
    pub fn new(data_dir: PathBuf, opener: Arc<dyn TransportOpener>) -> Self {
        Self {
            data_dir,
            listen: DEFAULT_LISTEN,
            opener,
            ping_interval: DEFAULT_PING_INTERVAL,
            client_name: "kas connect".to_owned(),
        }
    }
}

/// State shared by the WebSocket routes.
#[derive(Clone)]
pub(crate) struct ConnectState {
    pub(crate) registry: Arc<Registry>,
    pub(crate) token: Arc<str>,
    pub(crate) closing: watch::Receiver<bool>,
}

/// A bound sidecar, ready to serve.
pub struct Sidecar {
    listener: TcpListener,
    state: ConnectState,
    closing: watch::Sender<bool>,
}

impl Sidecar {
    /// Loads or creates the private files, starts a link per stored device and binds the port.
    ///
    /// # Errors
    /// [`ConnectError`] for a non-loopback address, unreadable files or a busy port.
    pub async fn bind(options: SidecarOptions) -> Result<Self, ConnectError> {
        if !options.listen.ip().is_loopback() {
            return Err(ConnectError::NotLoopback(options.listen));
        }
        super::session::install_tls_provider();
        create_private_dir(&options.data_dir)?;
        let keys = Arc::new(DeviceKeys::load_or_create(
            &options.data_dir.join(CLIENT_KEY_FILE),
        )?);
        let token = load_or_create_token(&options.data_dir, TOKEN_FILE)?;
        let store = Arc::new(Mutex::new(DeviceStore::load(&options.data_dir)?));
        let listener = TcpListener::bind(options.listen)
            .await
            .map_err(|source| ConnectError::io("bind the sidecar port", source))?;
        let own_port = listener
            .local_addr()
            .map_err(|source| ConnectError::io("read the sidecar address", source))?
            .port();
        let ctx = Arc::new(LinkContext {
            keys,
            opener: options.opener,
            board: Arc::new(StatusBoard::new()),
            store,
            ping_interval: options.ping_interval,
        });
        let (closing, closing_rx) = watch::channel(false);
        Ok(Self {
            listener,
            state: ConnectState {
                registry: Arc::new(Registry::start(
                    ctx,
                    options.client_name,
                    vec![own_port, DAEMON_PORT, DEFAULT_LISTEN.port()],
                )),
                token: Arc::from(token),
                closing: closing_rx,
            },
            closing,
        })
    }

    /// The address actually bound (useful with port 0).
    ///
    /// # Errors
    /// [`ConnectError`] when the socket has no local address.
    pub fn local_addr(&self) -> Result<SocketAddr, ConnectError> {
        self.listener
            .local_addr()
            .map_err(|source| ConnectError::io("read the sidecar address", source))
    }

    /// Serves until `shutdown` completes, then closes every device link and transport.
    ///
    /// # Errors
    /// [`ConnectError`] when the listener fails.
    pub async fn serve(
        self,
        shutdown: impl Future<Output = ()> + Send + 'static,
    ) -> Result<(), ConnectError> {
        let registry = Arc::clone(&self.state.registry);
        let closing = self.closing;
        let router = Router::new()
            .route("/control", get(upgrade_control))
            .route("/devices/{device}/ui", get(upgrade_proxy))
            .layer(axum::middleware::from_fn(loopback_only))
            .with_state(self.state);
        let result = axum::serve(
            self.listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async move {
            shutdown.await;
            let _ = closing.send(true);
        })
        .await
        .map_err(|source| ConnectError::io("serve the sidecar", source));
        registry.shutdown().await;
        result
    }
}

pub(super) fn create_private_dir(dir: &std::path::Path) -> Result<(), ConnectError> {
    let io = |source| ConnectError::io("create the data dir", source);
    if dir.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(dir).map_err(io)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).map_err(io)?;
    }
    Ok(())
}

/// Refuses every non-loopback peer before any route runs.
async fn loopback_only(
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    if peer.ip().is_loopback() {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

async fn upgrade_control(ws: WebSocketUpgrade, State(state): State<ConnectState>) -> Response {
    ws.on_upgrade(move |socket| control::serve(socket, state))
}

async fn upgrade_proxy(
    ws: WebSocketUpgrade,
    Path(device): Path<String>,
    State(state): State<ConnectState>,
) -> Response {
    ws.on_upgrade(move |socket| proxy::serve(socket, device, state))
}

/// Checks the version and token of a first `hello` frame.
pub(crate) fn check_hello(
    protocol_version: u32,
    given: &str,
    expected: &str,
) -> Result<(), ApiError> {
    if protocol_version != PROTOCOL_VERSION {
        return Err(ApiError {
            code: ErrorCode::VersionMismatch,
            message: format!("client protocol {protocol_version}, sidecar {PROTOCOL_VERSION}"),
        });
    }
    if !ct_eq(given.as_bytes(), expected.as_bytes()) {
        return Err(ApiError {
            code: ErrorCode::Unauthorized,
            message: "invalid sidecar token".into(),
        });
    }
    Ok(())
}
