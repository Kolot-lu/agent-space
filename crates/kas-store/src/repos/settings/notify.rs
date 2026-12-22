//! Persisted notification event switches.

use super::SqliteSettingsRepo;
use crate::error::StoreError;
use crate::repos::{blocking, collect_rows};
use kas_app::{AppResult, EnabledKinds, NoticeKind, NotifyPrefsStore};
use rusqlite::params;

#[async_trait::async_trait]
impl NotifyPrefsStore for SqliteSettingsRepo {
    async fn load(&self) -> AppResult<Option<EnabledKinds>> {
        blocking(&self.db, |conn| {
            let mut stmt = conn
                .prepare("SELECT kind, enabled FROM settings_notify")
                .map_err(StoreError::from)?;
            let rows = collect_rows(
                stmt.query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })
                .map_err(StoreError::from)?,
            )?;
            if rows.is_empty() {
                return Ok(None);
            }
            let mut kinds = EnabledKinds::defaults();
            for (name, enabled) in rows {
                if let Some(kind) = NoticeKind::from_name(&name) {
                    kinds.set(kind, enabled != 0);
                }
            }
            Ok(Some(kinds))
        })
        .await
    }

    async fn save(&self, kinds: &EnabledKinds) -> AppResult<()> {
        let entries = kinds.entries();
        blocking(&self.db, move |conn| {
            let tx = conn.transaction().map_err(StoreError::from)?;
            for (kind, enabled) in entries {
                tx.execute(
                    "INSERT INTO settings_notify (kind, enabled) VALUES (?1, ?2)
                     ON CONFLICT(kind) DO UPDATE SET enabled = excluded.enabled",
                    params![kind.name(), i64::from(enabled)],
                )
                .map_err(StoreError::from)?;
            }
            tx.commit().map_err(StoreError::from)?;
            Ok(())
        })
        .await
    }
}
