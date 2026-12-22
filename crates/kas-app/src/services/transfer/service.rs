//! [`TransferService`]: shared state and limits for uploads and downloads.

use super::download::DownloadEntry;
use crate::ports::{TransferFiles, UploadRepo};
use crate::services::{AttachmentService, lock};
use crate::{AppError, AppResult, Deps};
use kas_domain::{DownloadId, UploadId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Raw bytes carried by one chunk (1 MiB).
pub const CHUNK_BYTES: u32 = 1024 * 1024;

/// Largest accepted file or zipped folder (2 GiB).
pub const UPLOAD_MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// How long an untouched partial upload or download lives (24 h).
pub(super) const STALE_AFTER: Duration = Duration::from_hours(24);

const GIB: u64 = 1024 * 1024 * 1024;

/// Moves files of any size to and from a project's store in chunks.
pub struct TransferService {
    pub(super) deps: Deps,
    pub(super) files: Arc<dyn TransferFiles>,
    pub(super) uploads: Arc<dyn UploadRepo>,
    pub(super) attachments: AttachmentService,
    locks: Mutex<HashMap<UploadId, Arc<tokio::sync::Mutex<()>>>>,
    pub(super) downloads: Mutex<HashMap<DownloadId, DownloadEntry>>,
}

impl TransferService {
    /// Builds a service over the shared dependencies and the two transfer ports.
    #[must_use]
    pub fn new(deps: Deps, files: Arc<dyn TransferFiles>, uploads: Arc<dyn UploadRepo>) -> Self {
        Self {
            attachments: AttachmentService::new(deps.clone()),
            deps,
            files,
            uploads,
            locks: Mutex::default(),
            downloads: Mutex::default(),
        }
    }

    /// One lock per upload, so two chunks of the same upload never interleave.
    pub(super) fn upload_lock(&self, id: UploadId) -> Arc<tokio::sync::Mutex<()>> {
        Arc::clone(lock(&self.locks).entry(id).or_default())
    }

    pub(super) fn forget_lock(&self, id: UploadId) {
        lock(&self.locks).remove(&id);
    }
}

/// `Validation` for a file that is empty or over [`UPLOAD_MAX_BYTES`].
pub(super) fn check_size(size: u64) -> AppResult<()> {
    if size == 0 {
        return Err(AppError::Validation("File is empty.".into()));
    }
    if size > UPLOAD_MAX_BYTES {
        let gb = size.div_ceil(GIB);
        return Err(AppError::Validation(format!(
            "File is too large ({gb} GB). The limit is 2 GB."
        )));
    }
    Ok(())
}

pub(super) fn not_found(entity: &'static str, id: &impl ToString) -> AppError {
    AppError::NotFound {
        entity,
        id: id.to_string(),
    }
}
