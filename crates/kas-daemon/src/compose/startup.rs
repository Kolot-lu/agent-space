//! Listener bind, store open, checkpoint prune and crash recovery.

use super::data;
use kas_app::{AgentService, CheckpointService};
use kas_store::Store;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;

use crate::config::Config;

/// Bound listener and opened store, ready for adapter wiring.
pub(super) struct BoundStore {
    /// Listener already bound to `config.bind_addr`.
    pub listener: TcpListener,
    /// Real bound address (`bind_addr` may ask for port `0`).
    pub bound_addr: SocketAddr,
    /// Opened SQLite store.
    pub store: Store,
}

/// Creates the data dir, binds the listener, applies a staged restore, then opens the store.
///
/// Bind runs before pending-restore and store open so a taken port cannot mutate the live data dir.
///
/// # Errors
/// Returns I/O, restore, or store-open failures. Schema-too-new becomes
/// [`super::SchemaTooNewError`].
pub(super) async fn bind_and_open_store(config: &Config) -> anyhow::Result<BoundStore> {
    if !config.bind_addr.ip().is_loopback() && !config.allow_remote {
        anyhow::bail!(
            "refusing to listen on {}: it is not a loopback address. Pass --allow-remote to accept paired remote devices, or bind to 127.0.0.1",
            config.bind_addr
        );
    }
    std::fs::create_dir_all(&config.data_dir).map_err(|source| {
        anyhow::anyhow!("create data dir {}: {source}", config.data_dir.display())
    })?;
    // Bind first: a failure here must leave the data dir untouched (no restore, no open).
    let listener = TcpListener::bind(config.bind_addr)
        .await
        .map_err(|err| anyhow::anyhow!("bind {}: {err}", config.bind_addr))?;
    let bound_addr = listener
        .local_addr()
        .map_err(|err| anyhow::anyhow!("resolve bound address: {err}"))?;
    data::apply_staged_restore(&config.data_dir)?;
    let store = data::open_store(&config.db_path())
        .map_err(|err| err.context(crate::update::StoreUnavailable))?;
    Ok(BoundStore {
        listener,
        bound_addr,
        store,
    })
}

/// Resumes merge-queue workers and prunes finished entries older than 30 days.
pub(super) fn spawn_merge_queue_resume(queue: Arc<kas_app::MergeQueueService>) {
    tokio::spawn(async move {
        if let Err(err) = queue.resume().await {
            tracing::warn!(%err, "merge queue resume on daemon start failed");
        }
    });
}

/// Starts the poller of every project that has a forge connection.
pub(super) fn spawn_forge_resume(forge: Arc<kas_app::ForgeService>) {
    tokio::spawn(async move {
        if let Err(err) = forge.resume().await {
            tracing::warn!(%err, "forge resume on daemon start failed");
        }
    });
}

/// Starts a best-effort checkpoint prune on daemon start.
pub(super) fn spawn_checkpoint_prune(checkpoints: Arc<CheckpointService>) {
    tokio::spawn(async move {
        if let Err(err) = checkpoints.prune().await {
            tracing::warn!(%err, "checkpoint prune on daemon start failed");
        }
    });
}

/// Transitions in-flight agents to Stopped before settings, provider setup and memory are built.
///
/// # Errors
/// Returns crash-recovery failures from [`AgentService::recover_after_crash`].
pub(super) async fn recover_agents(agents: &AgentService) -> anyhow::Result<()> {
    let recovered = agents
        .recover_after_crash()
        .await
        .map_err(|err| anyhow::anyhow!("crash recovery: {err}"))?;
    tracing::info!(
        count = recovered.len(),
        "crash recovery: transitioned in-flight agents to Stopped"
    );
    Ok(())
}
