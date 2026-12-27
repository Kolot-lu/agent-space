//! Listener bind, store open, vault unlock, checkpoint prune and crash recovery.

use super::data;
use super::services::AppServices;
use kas_app::ports::FeedRepo;
use kas_app::{
    AgentService, CheckpointService, CommandService, MailboxService, ProviderSetupService,
    SecretStore,
};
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
fn spawn_forge_resume(forge: Arc<kas_app::ForgeService>) {
    tokio::spawn(async move {
        if let Err(err) = forge.resume().await {
            tracing::warn!(%err, "forge resume on daemon start failed");
        }
    });
}

/// Longest pause between attempts to open a vault that failed to open.
const VAULT_RETRY_MAX: std::time::Duration = std::time::Duration::from_secs(60);

/// Opens the vault on a blocking thread right after start, so a password prompt shows while
/// the user is at the app. Nothing waits for it: provider cards show "checking" until it opens,
/// then settle. A failed attempt is retried with a growing pause.
fn spawn_vault_unlock(vault: Arc<dyn SecretStore>, setup: Arc<ProviderSetupService>) {
    tokio::spawn(async move {
        let mut pause = std::time::Duration::from_secs(1);
        loop {
            let store = Arc::clone(&vault);
            match tokio::task::spawn_blocking(move || store.unlock()).await {
                Ok(Ok(())) => break,
                Ok(Err(err)) => tracing::warn!(%err, "secrets: vault did not open; retrying"),
                Err(err) => tracing::warn!(%err, "secrets: vault unlock task failed; retrying"),
            }
            tokio::time::sleep(pause).await;
            pause = (pause * 2).min(VAULT_RETRY_MAX);
        }
        setup.vault_opened().await;
    });
}

/// Starts the background work of the assembled services.
pub(super) fn spawn_service_tasks(
    vault: Arc<dyn SecretStore>,
    services: &AppServices,
    feed: Arc<dyn FeedRepo>,
) {
    services.mailbox.bind_feed(feed);
    spawn_forge_resume(Arc::clone(&services.forge));
    spawn_vault_unlock(vault, Arc::clone(&services.provider_setup));
    spawn_held_mail_release(Arc::clone(&services.mailbox));
}

/// How often held mail is checked again.
const HELD_MAIL_TICK: std::time::Duration = std::time::Duration::from_secs(30);

/// Delivers mail the loop guard held, once the rule allows it, without waiting for a new
/// message or a turn end.
fn spawn_held_mail_release(mailbox: Arc<MailboxService>) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(HELD_MAIL_TICK).await;
            mailbox.release_held().await;
        }
    });
}

/// Tells agents which of their commands the last daemon left without a result. Runs after
/// every service is bound, so a woken agent starts under the usual cap and queue.
pub(super) fn spawn_lost_command_report(commands: Arc<CommandService>) {
    tokio::spawn(async move {
        match commands.report_lost().await {
            Ok(0) => {}
            Ok(count) => tracing::info!(count, "reported commands lost in the restart"),
            Err(err) => tracing::warn!(%err, "report of lost commands failed"),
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

/// Puts agents the daemon cut off to sleep before settings, provider setup and memory are built.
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
        "crash recovery: agents the daemon cut off now sleep"
    );
    Ok(())
}
