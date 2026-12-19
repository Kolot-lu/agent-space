//! Background storage scans and the automatic cleanup job.

use kas_app::StorageService;
use std::sync::Arc;
use std::time::Duration;

const STARTUP_DELAY: Duration = Duration::from_secs(30);
const SCAN_INTERVAL: Duration = Duration::from_mins(15);

/// Starts the storage scan and auto-cleanup loop with the production delays.
pub(crate) fn spawn_storage_jobs(storage: Arc<StorageService>) {
    tokio::spawn(run_storage_jobs(storage, STARTUP_DELAY, SCAN_INTERVAL));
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

async fn run_cycle(storage: &StorageService) {
    storage.scan_all().await;
    storage.auto_all().await;
}
