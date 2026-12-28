//! Remote device access wiring: device key, service and audit pruning.

use crate::config::Config;
use kas_app::{Deps, RemoteAccessService};
use kas_protocol::UNNAMED_DAEMON_NAME;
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

/// The name devices pairing with this daemon see.
fn host_label() -> String {
    let env = ["HOSTNAME", "COMPUTERNAME"]
        .iter()
        .filter_map(|name| std::env::var(name).ok());
    // A systemd service has neither variable, so the system is asked too.
    pick_host_label(env, || sysinfo::System::host_name().ok())
}

fn pick_host_label(
    env: impl IntoIterator<Item = String>,
    system: impl FnOnce() -> Option<String>,
) -> String {
    let clean = |value: String| {
        let value = value.trim().to_owned();
        (!value.is_empty()).then_some(value)
    };
    env.into_iter()
        .find_map(clean)
        .or_else(|| system().and_then(clean))
        .unwrap_or_else(|| UNNAMED_DAEMON_NAME.to_owned())
}

#[cfg(test)]
mod tests {
    use super::pick_host_label;

    #[test]
    fn the_environment_wins_over_the_system() {
        let env = ["  ".to_owned(), "from-env".to_owned()];
        assert_eq!(pick_host_label(env, || Some("system".into())), "from-env");
    }

    #[test]
    fn an_empty_environment_falls_back_to_the_system_name() {
        assert_eq!(
            pick_host_label([String::new()], || Some("build-box\n".into())),
            "build-box"
        );
        assert_eq!(pick_host_label([], || None), "kas daemon");
    }
}
