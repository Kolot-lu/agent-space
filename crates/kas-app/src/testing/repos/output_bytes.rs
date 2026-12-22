//! In-memory [`OutputBytesRepo`].

use crate::AppResult;
use crate::ports::{OutputBytes, OutputBytesFilter, OutputBytesRepo, OutputRunRef};
use crate::testing::util::lock;
use kas_domain::CommandId;
use std::collections::HashMap;
use std::sync::Mutex;

struct Row {
    run: OutputRunRef,
    bytes: OutputBytes,
}

/// In-memory command-output byte counters.
pub struct FakeOutputBytesRepo {
    rows: Mutex<HashMap<CommandId, Row>>,
}

impl FakeOutputBytesRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self {
            rows: Mutex::new(HashMap::new()),
        }
    }

    fn upsert(&self, run: &OutputRunRef, update: impl FnOnce(&mut OutputBytes)) {
        let mut rows = lock(&self.rows);
        let row = rows.entry(run.run).or_insert_with(|| Row {
            run: run.clone(),
            bytes: OutputBytes::default(),
        });
        row.run = run.clone();
        update(&mut row.bytes);
    }
}

impl Default for FakeOutputBytesRepo {
    fn default() -> Self {
        Self::new()
    }
}

fn matches_filter(row: &Row, filter: &OutputBytesFilter) -> bool {
    if row.run.at < filter.since {
        return false;
    }
    if filter
        .project
        .is_some_and(|project| row.run.project != project)
    {
        return false;
    }
    if filter
        .agent
        .is_some_and(|agent| row.run.agent != Some(agent))
    {
        return false;
    }
    true
}

#[async_trait::async_trait]
impl OutputBytesRepo for FakeOutputBytesRepo {
    async fn set_raw(&self, run: &OutputRunRef, raw_bytes: u64) -> AppResult<()> {
        self.upsert(run, |bytes| bytes.raw_bytes = raw_bytes);
        Ok(())
    }

    async fn add_delivered(&self, run: &OutputRunRef, bytes: u64) -> AppResult<()> {
        self.upsert(run, |row| {
            row.delivered_bytes = row.delivered_bytes.saturating_add(bytes);
        });
        Ok(())
    }

    async fn totals(&self, filter: OutputBytesFilter) -> AppResult<OutputBytes> {
        let mut out = OutputBytes::default();
        for row in lock(&self.rows)
            .values()
            .filter(|row| matches_filter(row, &filter))
        {
            out.raw_bytes = out.raw_bytes.saturating_add(row.bytes.raw_bytes);
            out.delivered_bytes = out
                .delivered_bytes
                .saturating_add(row.bytes.delivered_bytes);
        }
        Ok(out)
    }
}
