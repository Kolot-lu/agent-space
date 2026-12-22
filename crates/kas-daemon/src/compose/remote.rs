//! Remote device access wiring: device key, service and audit pruning.

use crate::config::Config;
use kas_app::{Deps, RemoteAccessService};
use kas_remote::{DeviceKeys, Ed25519DeviceCrypto};
use kas_store::Store;
use std::sync::Arc;

/// File name of the daemon identity inside the data dir.
pub(super) const DEVICE_KEY_FILE: &str = "device.key";

/// Loads or creates the daemon identity, builds the service and prunes old audit rows.
///
/// # Errors
/// Returns key file failures; the daemon must not start with an unreadable identity.
pub(super) fn build_remote(
    config: &Config,
    store: &Store,
    deps: &Deps,
) -> anyhow::Result<Arc<RemoteAccessService>> {
    let keys = DeviceKeys::load_or_create(&config.data_dir.join(DEVICE_KEY_FILE))
        .map_err(|err| anyhow::anyhow!("device key: {err}"))?;
    let remote = Arc::new(RemoteAccessService::new(
        Arc::new(store.paired_clients()),
        Arc::new(store.remote_audit()),
        Arc::new(Ed25519DeviceCrypto::new(keys)),
        Arc::clone(&deps.clock),
        Arc::clone(&deps.bus),
        host_label(),
    ));
    let pruner = Arc::clone(&remote);
    tokio::spawn(async move {
        if let Err(err) = pruner.prune_audit().await {
            tracing::warn!(%err, "remote audit prune on daemon start failed");
        }
    });
    Ok(remote)
}

fn host_label() -> String {
    ["HOSTNAME", "COMPUTERNAME"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .map(|value| value.trim().to_owned())
        .find(|value| !value.is_empty())
        .unwrap_or_else(|| "kas daemon".to_owned())
}
