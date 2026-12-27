//! In-memory [`CommandJournalRepo`](crate::ports::CommandJournalRepo).

use crate::ports::CommandJournalRepo;
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{CommandId, CommandRun};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// In-memory command journal keyed by run id.
#[derive(Default)]
pub struct InMemoryCommandJournal {
    rows: Mutex<BTreeMap<CommandId, CommandRun>>,
    broken: AtomicBool,
}

impl InMemoryCommandJournal {
    /// Empty journal.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes every write fail from now on.
    pub fn break_writes(&self) {
        self.broken.store(true, Ordering::SeqCst);
    }

    fn writable(&self) -> AppResult<()> {
        if self.broken.load(Ordering::SeqCst) {
            return Err(AppError::Storage("journal broken on purpose".to_owned()));
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl CommandJournalRepo for InMemoryCommandJournal {
    async fn save(&self, run: &CommandRun) -> AppResult<()> {
        self.writable()?;
        lock(&self.rows).insert(run.id(), run.clone());
        Ok(())
    }

    async fn remove(&self, id: CommandId) -> AppResult<()> {
        self.writable()?;
        lock(&self.rows).remove(&id);
        Ok(())
    }

    async fn list(&self) -> AppResult<Vec<CommandRun>> {
        let mut runs: Vec<CommandRun> = lock(&self.rows).values().cloned().collect();
        runs.sort_by_key(|run| (run.queued_at(), run.id()));
        Ok(runs)
    }
}
