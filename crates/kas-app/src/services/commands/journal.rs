//! Keeps the durable journal in step with the runs in memory.

use super::CommandService;
use kas_domain::CommandId;

impl CommandService {
    /// Writes the current state of `id`: an ended run leaves the journal, except while the
    /// daemon stops, so the next start can report it. A failed write is only logged.
    pub(super) async fn record(&self, id: CommandId) {
        let Some(journal) = &self.deps.journal else {
            return;
        };
        // One write at a time, each reading the state inside the lock: a late write of an
        // earlier state cannot bring a removed entry back.
        let _order = self.journal_order.lock().await;
        let run = {
            let state = self.lock_state();
            state
                .runs
                .get(&id)
                .filter(|run| state.stopping || !run.status().is_finished())
                .cloned()
        };
        let written = match run {
            Some(run) => journal.save(&run).await,
            None => journal.remove(id).await,
        };
        if let Err(err) = written {
            tracing::warn!(%id, %err, "command journal write failed");
        }
    }

    /// Whether [`Self::shutdown`] has begun: nothing starts and no result is announced.
    pub(super) fn is_stopping(&self) -> bool {
        self.lock_state().stopping
    }
}
