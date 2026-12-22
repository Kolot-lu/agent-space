//! Chunked file transfer wiring: part files on disk, unfinished-upload rows, start-up cleanup.

use kas_app::{Deps, TransferFiles, TransferService, UploadRepo};
use kas_runtime::FsTransferFiles;
use kas_store::Store;
use std::path::Path;
use std::sync::Arc;

/// Builds the process-wide transfer service and sweeps abandoned transfers once, in the background.
///
/// # Errors
/// Returns an error when the part-file root cannot be created.
pub(super) fn build(
    store: &Store,
    deps: &Deps,
    data_dir: &Path,
) -> anyhow::Result<Arc<TransferService>> {
    let files =
        FsTransferFiles::new(data_dir).map_err(|err| anyhow::anyhow!("transfer files: {err}"))?;
    let service = Arc::new(TransferService::new(
        deps.clone(),
        Arc::new(files) as Arc<dyn TransferFiles>,
        Arc::new(store.uploads()) as Arc<dyn UploadRepo>,
    ));
    let sweeper = Arc::clone(&service);
    tokio::spawn(async move {
        if let Err(err) = sweeper.sweep_stale().await {
            tracing::warn!(error = %err, "stale transfer cleanup failed");
        }
    });
    Ok(service)
}
