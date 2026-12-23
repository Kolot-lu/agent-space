//! The iroh endpoint of a daemon started with `--iroh`.

use super::remote::DEVICE_KEY_FILE;
use crate::iroh_info;
use kas_app::RemoteAccessService;
use kas_domain::ClientKey;
use kas_protocol::ForwardStatus;
use kas_remote::{
    DeviceKeys, ForwardGate, IrohAcceptor, IrohSettings, PairingWindow, RepoGate, Revocation,
};
use kas_server::{ForwardAdmission, UiServer};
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
    let forward = Arc::new(AdmissionGate(server.forward_admission()));
    let acceptor = IrohAcceptor::start_with_forwards(&keys, settings, gate, ui_addr, forward)
        .await
        .map_err(|err| anyhow::anyhow!("{err}"))?;
    advertise(&acceptor, data_dir.to_path_buf()).await;
    Ok(Some(acceptor))
}

/// Lets the iroh endpoint ask the server's forward rules about each stream.
struct AdmissionGate(Arc<ForwardAdmission>);

#[async_trait::async_trait]
impl ForwardGate for AdmissionGate {
    async fn admit(&self, key: &ClientKey, port: u16, open: bool) -> ForwardStatus {
        self.0.admit(key, port, open).await
    }

    fn revocation(&self, key: ClientKey) -> Revocation {
        self.0.revocation(key)
    }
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
