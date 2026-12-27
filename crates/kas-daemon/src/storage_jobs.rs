//! Background storage scans, automatic cleanup and the disk-space loop.

use kas_app::StorageService;
use std::sync::Arc;
use std::time::Duration;

const STARTUP_DELAY: Duration = Duration::from_secs(30);
const SCAN_INTERVAL: Duration = Duration::from_mins(15);
const DISK_INTERVAL: Duration = Duration::from_secs(60);

/// Starts the storage scan, auto-cleanup and disk-space loops with production delays.
pub(crate) fn spawn_storage_jobs(storage: Arc<StorageService>) {
    tokio::spawn(run_storage_jobs(
        Arc::clone(&storage),
        STARTUP_DELAY,
        SCAN_INTERVAL,
    ));
    tokio::spawn(run_disk_jobs(storage, DISK_INTERVAL));
}

async fn run_storage_jobs(
    storage: Arc<StorageService>,
    startup_delay: Duration,
    interval: Duration,
) {
    tokio::time::sleep(startup_delay).await;
    run_cycle(&storage).await;
    loop {
        tokio::time::sleep(interval).await;
        run_cycle(&storage).await;
    }
}

async fn run_disk_jobs(storage: Arc<StorageService>, interval: Duration) {
    storage.empty_build_trash().await;
    storage.check_disk().await;
    loop {
        tokio::time::sleep(interval).await;
        storage.check_disk().await;
        storage.enforce_build_budget().await;
    }
}

async fn run_cycle(storage: &StorageService) {
    storage.scan_all().await;
    storage.auto_all().await;
    storage.enforce_build_budget().await;
}
