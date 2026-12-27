//! Durable list of command runs that have not ended, so a daemon restart can report them.

use crate::AppResult;
use kas_domain::{CommandId, CommandRun};

/// Runs whose result their owner still waits for. A [`CommandRun`] holds no environment
/// values, secret values or output, so none are stored.
#[async_trait::async_trait]
pub trait CommandJournalRepo: Send + Sync {
    /// Stores `run`, replacing an entry with the same id.
    ///
    /// # Errors
    /// Storage failures.
    async fn save(&self, run: &CommandRun) -> AppResult<()>;

    /// Removes the entry of `id`; a missing one is not an error.
    ///
    /// # Errors
    /// Storage failures.
    async fn remove(&self, id: CommandId) -> AppResult<()>;

    /// Every entry, oldest queued first.
    ///
    /// # Errors
    /// Storage failures.
    async fn list(&self) -> AppResult<Vec<CommandRun>>;
}
