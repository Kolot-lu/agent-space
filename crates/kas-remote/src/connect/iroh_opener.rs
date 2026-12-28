//! The sidecar side of iroh: a loopback listener that pipes every connection into a new stream.

use super::files::CLIENT_KEY_FILE;
use super::forward::{IrohDial, TunnelForwards};
use super::iroh_target::IrohTarget;
use super::server::create_private_dir;
use super::transport::{OpenedTransport, TransportError, TransportOpener};
use crate::DeviceKeys;
use crate::endpoint::{ALPN, CLOSE_UNAUTHORIZED, IrohSettings, Tune, path, pipe};
use futures_util::StreamExt;
use iroh::endpoint::{Connection, ConnectionError, PathEvent};
use iroh::{Endpoint, EndpointAddr, TransportAddr};
use kas_protocol::{ConnectPath, Transport};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinHandle;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const CLOSE_NORMAL: u8 = 0;

/// Opens `Iroh` transports and hands every other transport to `inner`.
pub struct IrohOpener {
    keys: Arc<DeviceKeys>,
    inner: Arc<dyn TransportOpener>,
    tune: Option<Tune>,
}

impl IrohOpener {
    /// Uses the laptop's `client.key` (created if missing) as the endpoint key.
    ///
    /// # Errors
    /// [`TransportError`] when the key file cannot be read or created.
    pub fn for_data_dir(
        data_dir: &Path,
        inner: Arc<dyn TransportOpener>,
    ) -> Result<Self, TransportError> {
        create_private_dir(data_dir).map_err(|err| TransportError(err.to_string()))?;
        let keys = DeviceKeys::load_or_create(&data_dir.join(CLIENT_KEY_FILE))
            .map_err(|err| TransportError(err.to_string()))?;
        Ok(Self {
            keys: Arc::new(keys),
            inner,
            tune: None,
        })
    }

    /// Applies the tuning of `settings` to every endpoint this opener builds (tests).
    #[cfg(feature = "testing")]
    #[must_use]
    pub fn with_settings(mut self, settings: &IrohSettings) -> Self {
        self.tune = settings.tune();
        self
    }
}

#[async_trait::async_trait]
impl TransportOpener for IrohOpener {
    async fn open(&self, transport: &Transport) -> Result<OpenedTransport, TransportError> {
        if !matches!(transport, Transport::Iroh { .. }) {
            return self.inner.open(transport).await;
        }
        let target = IrohTarget::parse(transport)?;
        // A pinned relay replaces the n0 defaults; with none, the n0 lookup finds the daemon.
        let pinned = target.relay.is_some();
        let settings = IrohSettings::from_parts(target.relay.clone(), pinned, self.tune.clone());
        let endpoint = settings
            .builder(&self.keys, Vec::new())
            .bind()
            .await
            .map_err(|err| TransportError(format!("could not start iroh: {err}")))?;
        let addr = target.addr();
        let result = dial(&endpoint, addr.clone()).await;
        if result.is_err() {
            endpoint.close().await;
        }
        let (conn, listener) = result?;
        Ok(serve(endpoint, addr, conn, listener))
    }
}

async fn dial(
    endpoint: &Endpoint,
    addr: EndpointAddr,
) -> Result<(Connection, TcpListener), TransportError> {
    let conn = tokio::time::timeout(CONNECT_TIMEOUT, endpoint.connect(addr, ALPN))
        .await
        .map_err(|_| TransportError("the daemon did not answer over iroh in time".into()))?
        .map_err(|err| TransportError(format!("could not reach the daemon over iroh: {err}")))?;
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|err| TransportError(format!("could not open a local port: {err}")))?;
    Ok((conn, listener))
}

fn serve(
    endpoint: Endpoint,
    addr: EndpointAddr,
    conn: Connection,
    listener: TcpListener,
) -> OpenedTransport {
    let port = listener.local_addr().map_or(0, |addr| addr.port());
    let (path_tx, path_rx) = watch::channel(path::current_path(&conn));
    let tasks = vec![
        tokio::spawn(forward(listener, conn.clone())),
        tokio::spawn(follow_path(conn.clone(), path_tx)),
    ];
    let url = format!("ws://127.0.0.1:{port}/ui");
    let forwarder = TunnelForwards::new(IrohDial::new(endpoint.clone(), addr));
    let door = conn.clone();
    let guard = Guard {
        endpoint,
        conn,
        tasks,
    };
    OpenedTransport::live(url, path_rx, guard)
        .with_forwarder(Arc::new(forwarder))
        .with_refusal(Arc::new(move || refused(&door)))
}

/// Whether the daemon's gate closed the connection.
fn refused(conn: &Connection) -> bool {
    matches!(
        conn.close_reason(),
        Some(ConnectionError::ApplicationClosed(close)) if close.error_code == CLOSE_UNAUTHORIZED.into()
    )
}

/// Pipes each local connection into its own bidirectional stream.
async fn forward(listener: TcpListener, conn: Connection) {
    while let Ok((local, _)) = listener.accept().await {
        let conn = conn.clone();
        tokio::spawn(async move {
            if let Ok((send, recv)) = conn.open_bi().await {
                pipe(send, recv, local).await;
            }
        });
    }
}

/// Publishes the selected path whenever iroh switches between relay and direct.
async fn follow_path(conn: Connection, tx: watch::Sender<ConnectPath>) {
    let mut events = conn.path_events();
    while let Some(event) = events.next().await {
        let selected: Option<TransportAddr> = match event {
            PathEvent::Selected { remote_addr, .. } => Some(remote_addr),
            PathEvent::Lagged { .. } => None,
            _ => continue,
        };
        let now = selected.map_or_else(|| path::current_path(&conn), |a| path::connect_path(&a));
        tx.send_if_modified(|current| std::mem::replace(current, now) != now);
    }
}

/// Closes the listener, the connection and the endpoint when the transport is dropped.
struct Guard {
    endpoint: Endpoint,
    conn: Connection,
    tasks: Vec<JoinHandle<()>>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
        self.conn.close(CLOSE_NORMAL.into(), b"closed");
        let endpoint = self.endpoint.clone();
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move { endpoint.close().await });
        }
    }
}
