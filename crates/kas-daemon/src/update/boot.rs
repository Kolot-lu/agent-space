//! Startup decision, health confirmation, rollback and restart of the daemon.

use super::options::UpdateOptions;
use super::state_file::JsonStateFile;
use super::wire::UpdateRuntime;
use kas_app::{StartupAction, UpdateService, UpdateStateFile, mark_rolled_back, on_startup};
use kas_runtime::update::{
    Os, RestartEnv, SUPERVISED_ENV, cleanup_after_start, perform, restart_plan, rollback,
};
use kas_store::SqliteBackupStore;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// Added to a store-open failure so [`store_failed`] can tell it from a bind failure.
#[derive(Debug)]
pub struct StoreUnavailable;

impl std::fmt::Display for StoreUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("open the database")
    }
}

/// Counts this start of an `applying` update and decides what to do about it. A broken state
/// file is logged and ignored: the daemon must still start.
pub async fn begin(data_dir: &Path) -> StartupAction {
    match on_startup(&JsonStateFile::new(data_dir)).await {
        Ok(action) => action,
        Err(err) => {
            tracing::warn!(%err, "could not read update-state.json; starting normally");
            StartupAction::Normal
        }
    }
}

/// Decision after `compose` failed: roll back when the failure is the database of an update
/// that is still `applying`.
pub async fn store_failed(data_dir: &Path, error: &anyhow::Error) -> StartupAction {
    if error.downcast_ref::<StoreUnavailable>().is_none() {
        return StartupAction::Normal;
    }
    let text = format!("{error:#}");
    kas_app::on_store_failure(&JsonStateFile::new(data_dir), &text)
        .await
        .unwrap_or(StartupAction::Normal)
}

/// Puts the previous binary and the `before-update` backup back, records the rollback and
/// restarts. Returns only when that was not possible.
///
/// # Errors
/// The previous binary or the backup could not be restored, or the restart failed.
pub async fn rollback_and_restart(
    options: &UpdateOptions,
    data_dir: &Path,
    reason: &str,
) -> anyhow::Error {
    match restore_previous(options, data_dir, reason).await {
        Ok(()) => restart_now(options),
        Err(err) => err,
    }
}

async fn restore_previous(
    options: &UpdateOptions,
    data_dir: &Path,
    reason: &str,
) -> anyhow::Result<()> {
    tracing::error!(%reason, "rolling the update back");
    let state = JsonStateFile::new(data_dir);
    let record = state
        .load()
        .await
        .map_err(|err| anyhow::anyhow!("{err}"))?
        .ok_or_else(|| anyhow::anyhow!("no update record to roll back"))?;
    let (exe, os) = (options.exe_path(), Os::from_triple(&options.triple));
    tokio::task::spawn_blocking(move || rollback(&exe, os))
        .await?
        .map_err(|err| anyhow::anyhow!("restore the previous binary: {err}"))?;
    // An update of a host that had no database has no backup to put back.
    if !record.backup.is_empty() {
        let (dir, backup) = (data_dir.to_path_buf(), record.backup.clone());
        tokio::task::spawn_blocking(move || SqliteBackupStore::offline(dir).stage_restore(&backup))
            .await?
            .map_err(|err| anyhow::anyhow!("stage the backup {}: {err}", record.backup))?;
    }
    mark_rolled_back(&state, reason)
        .await
        .map_err(|err| anyhow::anyhow!("{err}"))?;
    Ok(())
}

/// Starts the daemon again as the supervisor or the OS expects. Returns only on failure.
#[must_use]
pub fn restart_now(options: &UpdateOptions) -> anyhow::Error {
    let flag = std::env::var_os(SUPERVISED_ENV).is_some_and(|value| value == "1");
    let argv = std::env::args_os().skip(1).collect();
    let env = RestartEnv::new(options.exe_path(), argv, flag);
    match perform(restart_plan(&env, Os::from_triple(&options.triple))) {
        Ok(never) => match never {},
        Err(err) => anyhow::anyhow!("restart the daemon: {err}"),
    }
}

/// Composes the daemon, rolling the update back first when the new binary cannot start. A
/// daemon that never updates has nothing to roll back.
///
/// # Errors
/// The compose error, or the failure to roll back (a successful rollback restarts the process
/// and does not return).
pub async fn compose_with_rollback(
    options: crate::ComposeOptions,
) -> anyhow::Result<(crate::Composed, StartupAction)> {
    let data_dir = options.config.data_dir.clone();
    let update = options.config.update.clone();
    let updates = update.refusal.is_none();
    let action = if updates {
        begin(&data_dir).await
    } else {
        StartupAction::Normal
    };
    if let StartupAction::Rollback { reason } = &action {
        return Err(rollback_and_restart(&update, &data_dir, reason).await);
    }
    match crate::compose(options).await {
        Ok(composed) => Ok((composed, action)),
        Err(err) if !updates => Err(err),
        Err(err) => match store_failed(&data_dir, &err).await {
            StartupAction::Rollback { reason } => {
                Err(rollback_and_restart(&update, &data_dir, &reason).await)
            }
            _ => Err(err),
        },
    }
}

/// Starts what follows a successful compose: the resume step, the health watch of a fresh
/// update, and the check/apply scheduler.
pub async fn start_background(runtime: &UpdateRuntime, action: &StartupAction) {
    after_recovery(runtime).await;
    if *action == StartupAction::Watch {
        watch_health(runtime);
    }
    if runtime.options.refusal.is_none() {
        spawn_scheduler(Arc::clone(&runtime.service));
    }
}

/// After the store is open and crashed agents are recovered: resumes the agents of an update.
pub async fn after_recovery(runtime: &UpdateRuntime) {
    if let Err(err) = runtime.service.after_restart().await {
        tracing::warn!(%err, "update follow-up after the restart failed");
    }
}

/// Confirms a watched update once the new binary has stayed up for the health delay.
pub fn watch_health(runtime: &UpdateRuntime) {
    let (service, options) = (Arc::clone(&runtime.service), runtime.options.clone());
    tokio::spawn(async move {
        tokio::time::sleep(options.health_delay).await;
        if let Err(err) = service.confirm().await {
            tracing::warn!(%err, "could not confirm the update");
        }
        cleanup_after_start(&options.exe_path());
    });
}

/// Checks the feed at start, then runs the one-minute scheduler step for the process lifetime.
pub fn spawn_scheduler(service: Arc<UpdateService>) {
    tokio::spawn(async move {
        if service.settings().check
            && let Err(err) = service.check().await
        {
            tracing::warn!(%err, "update check failed");
        }
        let mut ticker = tokio::time::interval(Duration::from_mins(1));
        ticker.tick().await;
        loop {
            ticker.tick().await;
            service.tick().await;
        }
    });
}
