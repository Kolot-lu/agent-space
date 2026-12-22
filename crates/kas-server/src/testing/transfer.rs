//! Transfer service on in-memory fakes for the `/ui` harness.

use kas_app::testing::{FakeTransferFiles, InMemoryUploadRepo};
use kas_app::{Deps, TransferFiles, TransferService, UploadRepo};
use std::sync::Arc;

/// A [`TransferService`] over in-memory part files and upload rows, plus the file fake.
#[must_use]
pub fn test_transfer_service(deps: &Deps) -> (Arc<TransferService>, Arc<FakeTransferFiles>) {
    let files = Arc::new(FakeTransferFiles::new());
    let service = Arc::new(TransferService::new(
        deps.clone(),
        Arc::clone(&files) as Arc<dyn TransferFiles>,
        Arc::new(InMemoryUploadRepo::new()) as Arc<dyn UploadRepo>,
    ));
    (service, files)
}
