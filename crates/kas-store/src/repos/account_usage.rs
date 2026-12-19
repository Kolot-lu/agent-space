//! SQLite [`AccountUsageRepo`](kas_app::AccountUsageRepo).

use crate::codec::from_json;
use crate::codec::time_to_nanos;
use crate::codec::to_json;
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::blocking;
use crate::repos::collect_rows;
use crate::repos::execute_unit;
use kas_app::{AccountUsageRepo, AppError, AppResult};
use kas_domain::AccountUsage;
use rusqlite::params;

/// SQLite-backed latest account-usage snapshot store.
#[derive(Clone)]
pub struct SqliteAccountUsageRepo {
    db: Db,
}

impl SqliteAccountUsageRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl AccountUsageRepo for SqliteAccountUsageRepo {
    async fn save(&self, usage: &AccountUsage) -> AppResult<()> {
        let provider = usage.provider.to_string();
        let observed_at = time_to_nanos(usage.observed_at)
            .map(|nanos| nanos.to_string())
            .map_err(AppError::from)?;
        let snapshot = to_json(usage).map_err(AppError::from)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO account_usage (provider, observed_at, snapshot)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(provider) DO UPDATE SET
                    observed_at = excluded.observed_at,
                    snapshot = excluded.snapshot",
                params![provider, observed_at, snapshot],
            )
        })
        .await
    }

    async fn list(&self) -> AppResult<Vec<AccountUsage>> {
        blocking(&self.db, |conn| {
            let mut stmt = conn
                .prepare("SELECT snapshot FROM account_usage ORDER BY provider")
                .map_err(StoreError::from)?;
            let rows = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(StoreError::from)?;
            let raw = collect_rows(rows)?;
            raw.into_iter()
                .map(|json| from_json(&json).map_err(AppError::from))
                .collect()
        })
        .await
    }
}
