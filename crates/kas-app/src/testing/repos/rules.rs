//! In-memory [`RuleRepo`].

use crate::AppResult;
use crate::ports::{MemoryRepo, RuleBatchRow, RuleRepo};
use crate::testing::util::lock;
use kas_domain::{MemoryRecordId, ProjectId, RuleMeta};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// In-memory [`RuleRepo`]. Listing joins on the paired [`MemoryRepo`].
pub struct FakeRuleRepo {
    rows: Mutex<HashMap<MemoryRecordId, RuleMeta>>,
    records: Arc<dyn MemoryRepo>,
    batches: Mutex<Vec<RuleBatchRow>>,
}

impl FakeRuleRepo {
    /// Empty rule-meta store that lists by looking up records in `records`.
    #[must_use]
    pub fn new(records: Arc<dyn MemoryRepo>) -> Self {
        Self {
            rows: Mutex::new(HashMap::new()),
            records,
            batches: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait::async_trait]
impl RuleRepo for FakeRuleRepo {
    async fn save(&self, meta: &RuleMeta) -> AppResult<()> {
        lock(&self.rows).insert(meta.record(), meta.clone());
        Ok(())
    }

    async fn get(&self, record: MemoryRecordId) -> AppResult<Option<RuleMeta>> {
        Ok(lock(&self.rows).get(&record).cloned())
    }

    async fn list(&self, project: ProjectId) -> AppResult<Vec<RuleMeta>> {
        let rows: Vec<RuleMeta> = lock(&self.rows).values().cloned().collect();
        let mut listed = Vec::new();
        for meta in rows {
            if self
                .records
                .get(meta.record())
                .await?
                .is_some_and(|record| record.project() == project)
            {
                listed.push(meta);
            }
        }
        listed.sort_by_key(RuleMeta::record);
        Ok(listed)
    }

    async fn save_batch(&self, rows: &[RuleBatchRow]) -> AppResult<()> {
        lock(&self.batches).extend_from_slice(rows);
        Ok(())
    }

    async fn batch(&self, project: ProjectId, batch: &str) -> AppResult<Vec<RuleBatchRow>> {
        Ok(lock(&self.batches)
            .iter()
            .filter(|row| row.project == project && row.batch == batch)
            .cloned()
            .collect())
    }

    async fn last_batch(&self, project: ProjectId) -> AppResult<Vec<RuleBatchRow>> {
        let rows = lock(&self.batches);
        let Some(last) = rows.iter().rev().find(|row| row.project == project) else {
            return Ok(Vec::new());
        };
        Ok(rows
            .iter()
            .filter(|row| row.batch == last.batch)
            .cloned()
            .collect())
    }

    async fn mark_batch_undone(&self, batch: &str) -> AppResult<()> {
        for row in lock(&self.batches)
            .iter_mut()
            .filter(|row| row.batch == batch)
        {
            row.undone = true;
        }
        Ok(())
    }
}
