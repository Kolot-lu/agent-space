//! In-memory [`PairedClientRepo`] and [`RemoteAuditRepo`].

use crate::AppResult;
use crate::ports::{PairedClientRepo, RemoteAuditRepo};
use crate::testing::util::lock;
use kas_domain::{ClientKey, PairedClient, RemoteAuditEntry};
use std::sync::Mutex;
use time::OffsetDateTime;

/// In-memory paired-client store.
#[derive(Default)]
pub struct FakePairedClientRepo {
    rows: Mutex<Vec<PairedClient>>,
}

impl FakePairedClientRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl PairedClientRepo for FakePairedClientRepo {
    async fn save(&self, client: &PairedClient) -> AppResult<()> {
        let mut rows = lock(&self.rows);
        rows.retain(|row| row.key() != client.key());
        rows.push(client.clone());
        Ok(())
    }

    async fn get(&self, key: &ClientKey) -> AppResult<Option<PairedClient>> {
        Ok(lock(&self.rows)
            .iter()
            .find(|row| row.key() == *key)
            .cloned())
    }

    async fn list(&self) -> AppResult<Vec<PairedClient>> {
        let mut rows = lock(&self.rows).clone();
        rows.sort_by(|a, b| {
            a.created_at()
                .cmp(&b.created_at())
                .then_with(|| a.key().as_bytes().cmp(b.key().as_bytes()))
        });
        Ok(rows)
    }
}

/// In-memory audit store.
#[derive(Default)]
pub struct FakeRemoteAuditRepo {
    rows: Mutex<Vec<RemoteAuditEntry>>,
}

impl FakeRemoteAuditRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl RemoteAuditRepo for FakeRemoteAuditRepo {
    async fn append(&self, entry: &RemoteAuditEntry) -> AppResult<()> {
        lock(&self.rows).push(entry.clone());
        Ok(())
    }

    async fn list(
        &self,
        limit: u32,
        client: Option<&ClientKey>,
    ) -> AppResult<Vec<RemoteAuditEntry>> {
        let rows = lock(&self.rows);
        let mut found: Vec<RemoteAuditEntry> = rows
            .iter()
            .filter(|row| client.is_none_or(|key| row.client_key == *key))
            .cloned()
            .collect();
        found.reverse();
        found.sort_by_key(|row| std::cmp::Reverse(row.at));
        found.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        Ok(found)
    }

    async fn prune_before(&self, cutoff: OffsetDateTime) -> AppResult<u32> {
        let mut rows = lock(&self.rows);
        let before = rows.len();
        rows.retain(|row| row.at >= cutoff);
        Ok(u32::try_from(before.saturating_sub(rows.len())).unwrap_or(u32::MAX))
    }
}
