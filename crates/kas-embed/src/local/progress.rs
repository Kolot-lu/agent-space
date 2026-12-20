//! Download-byte sampling for the local model cache.

use crate::error::{EmbedError, local_error};
use crate::model::TextModel;
use kas_app::ports::EmbedderStatus;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const POLL: Duration = Duration::from_millis(200);

/// Called whenever the local embedder's download or load state changes.
pub type DownloadProgressHook = Arc<dyn Fn(EmbedderStatus) + Send + Sync>;

type LoadTask = tokio::task::JoinHandle<Result<Arc<dyn TextModel>, EmbedError>>;

/// Bytes currently on disk under `path`. Missing directories count as zero.
/// Snapshot symlinks are skipped so Hugging Face blob files are counted once.
#[must_use]
pub(super) fn cache_bytes(path: &Path) -> u64 {
    let mut total = 0_u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push(entry.path());
            } else if meta.is_file() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

impl super::LocalEmbedder {
    /// Reports download samples to `hook`. Replaces any previous hook.
    pub fn set_progress_hook(&self, hook: DownloadProgressHook) {
        *crate::lock::lock(&self.progress) = Some(hook);
    }

    /// Loads the model if it is not already in memory. Used to retry after a failed download.
    ///
    /// # Errors
    /// Returns when the download or ONNX session cannot start.
    pub async fn prepare(&self) -> kas_app::AppResult<()> {
        crate::error::into_app_result(self.ensure_loaded().await.map(|_| ()))
    }

    /// Waits for `load`, sampling cache size until the loader finishes.
    pub(super) async fn await_load(
        &self,
        mut load: LoadTask,
    ) -> Result<Arc<dyn TextModel>, EmbedError> {
        loop {
            tokio::select! {
                outcome = &mut load => {
                    return outcome.map_err(|_| {
                        local_error("local embedding model load was cancelled")
                    })?;
                }
                () = tokio::time::sleep(POLL) => self.report_download(),
            }
        }
    }
}
