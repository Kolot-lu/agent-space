//! Persist one merge-queue step change.

use super::service::MergeQueueService;
use crate::AppResult;
use kas_domain::{MergeEntry, MergeStep};

impl MergeQueueService {
    /// Single write point for step changes.
    pub(super) async fn save_step(&self, entry: &MergeEntry) -> AppResult<()> {
        self.entries.update(entry).await?;
        self.publish(entry);
        Ok(())
    }

    /// Publishes one queue-entry change.
    pub(super) fn publish(&self, entry: &MergeEntry) {
        self.deps.bus.publish(crate::AppEvent::MergeQueueChanged {
            project: entry.project(),
            entry: entry.clone(),
        });
    }
}

/// Reloads `entry`, applies `mutate` and saves. Returns `false` when cancelled.
pub(super) async fn write_entry<F>(
    service: &MergeQueueService,
    entry: &mut MergeEntry,
    mutate: F,
) -> AppResult<bool>
where
    F: FnOnce(&mut MergeEntry) -> AppResult<()>,
{
    let stored = service.reload(entry.id()).await?;
    if matches!(stored.step(), MergeStep::Cancelled) {
        *entry = stored;
        return Ok(false);
    }
    *entry = stored;
    mutate(entry)?;
    service.save_step(entry).await?;
    Ok(true)
}
