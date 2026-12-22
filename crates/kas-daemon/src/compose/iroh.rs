//! The iroh endpoint of a daemon started with `--iroh`.

use super::remote::DEVICE_KEY_FILE;
use crate::iroh_info;
use kas_app::RemoteAccessService;
use kas_remote::{DeviceKeys, IrohAcceptor, IrohSettings, PairingWindow, RepoGate};
use kas_server::UiServer;
use kas_store::Store;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;

/// How long to wait for the home relay before giving up on advertising it.
const RELAY_WAIT: Duration = Duration::from_secs(60);

/// Starts the endpoint when iroh is on; with iroh off nothing is opened and a stale info file
/// from an earlier run is removed.
///
/// Accepted streams go to a separate loopback listener that serves only `/ui` and treats every
/// peer as remote, so a bridged peer can never use the local token login.
///
/// # Errors
/// Key file, listener and endpoint bind failures: a daemon asked to serve over iroh must not
/// start without it.
pub(super) async fn start(
    settings: Option<&IrohSettings>,
    data_dir: &Path,
    store: &Store,
    server: &UiServer,
    remote: Arc<RemoteAccessService>,
) -> anyhow::Result<Option<IrohAcceptor>> {
    let Some(settings) = settings else {
        iroh_info::clear(data_dir);
        return Ok(None);
    };
    let keys = DeviceKeys::load_or_create(&data_dir.join(DEVICE_KEY_FILE))
        .map_err(|err| anyhow::anyhow!("device key: {err}"))?;
    let bridge = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|err| anyhow::anyhow!("bridge listener: {err}"))?;
    let ui_addr = bridge.local_addr()?;
    let router = server.bridge_router();
    tokio::spawn(async move {
        let app = router.into_make_service_with_connect_info::<SocketAddr>();
        if let Err(err) = axum::serve(bridge, app).await {
            tracing::warn!(%err, "iroh bridge listener stopped");
        }
    });
    let window: PairingWindow = Arc::new(move || remote.pairing_open());
    let gate = Arc::new(RepoGate::new(Arc::new(store.paired_clients()), window));
    let acceptor = IrohAcceptor::start(&keys, settings, gate, ui_addr)
        .await
        .map_err(|err| anyhow::anyhow!("{err}"))?;
    advertise(&acceptor, data_dir.to_path_buf()).await;
    Ok(Some(acceptor))
}

/// Writes the endpoint id at once and the relay as soon as the endpoint has one.
async fn advertise(acceptor: &IrohAcceptor, data_dir: std::path::PathBuf) {
    let first = acceptor.hints(Duration::ZERO).await;
    iroh_info::write(&data_dir, &first);
    let acceptor = acceptor.clone();
    tokio::spawn(async move {
        let hints = acceptor.hints(RELAY_WAIT).await;
        if hints.relay.is_some() {
            iroh_info::write(&data_dir, &hints);
        }
    });
}
