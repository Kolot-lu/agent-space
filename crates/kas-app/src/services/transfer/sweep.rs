//! Start-up cleanup of abandoned transfers.

use super::service::{STALE_AFTER, TransferService};
use crate::AppResult;

impl TransferService {
    /// Deletes uploads untouched for 24 h (part and row) and leftover zip parts.
    ///
    /// Returns how many uploads and zips were removed.
    ///
    /// # Errors
    /// Returns storage and runtime failures.
    pub async fn sweep_stale(&self) -> AppResult<u32> {
        let cutoff = self.deps.clock.now() - STALE_AFTER;
        let mut removed = 0_u32;
        for record in self.uploads.stale(cutoff).await? {
            self.drop_upload(&record).await?;
            removed += 1;
        }
        removed += self.files.sweep_zips(STALE_AFTER).await?;
        if removed > 0 {
            tracing::info!(removed, "stale transfers removed");
        }
        Ok(removed)
    }
}
