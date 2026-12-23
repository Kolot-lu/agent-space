//! SQLite [`UpdateSettingsStore`](kas_app::UpdateSettingsStore): the single `update_settings` row.

use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit};
use kas_app::{AppResult, InstallMode, StoredUpdate, UpdateSettings, UpdateSettingsStore};
use rusqlite::{OptionalExtension, params};

/// SQLite-backed self-update settings.
#[derive(Clone)]
pub struct SqliteUpdateSettings {
    db: Db,
}

impl SqliteUpdateSettings {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

const fn install_token(mode: InstallMode) -> &'static str {
    match mode {
        InstallMode::Manual => "manual",
        InstallMode::WhenIdle => "when_idle",
    }
}

fn install_from_token(token: &str) -> InstallMode {
    if token == "manual" {
        InstallMode::Manual
    } else {
        InstallMode::WhenIdle
    }
}

#[async_trait::async_trait]
impl UpdateSettingsStore for SqliteUpdateSettings {
    async fn load(&self) -> AppResult<StoredUpdate> {
        blocking(&self.db, move |conn| {
            let row = conn
                .query_row(
                    "SELECT check_enabled, install, skipped_version, last_check_at
                     FROM update_settings WHERE id = 1",
                    [],
                    |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, Option<i64>>(3)?,
                        ))
                    },
                )
                .optional()
                .map_err(StoreError::from)?;
            Ok(
                row.map_or_else(StoredUpdate::default, |(check, install, skipped, last)| {
                    StoredUpdate {
                        settings: UpdateSettings {
                            check: check != 0,
                            install: install_from_token(&install),
                        },
                        skipped_version: skipped,
                        last_check_at: last,
                    }
                }),
            )
        })
        .await
    }

    async fn save(&self, stored: &StoredUpdate) -> AppResult<()> {
        let check = i64::from(stored.settings.check);
        let install = install_token(stored.settings.install);
        let skipped = stored.skipped_version.clone();
        let last = stored.last_check_at;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO update_settings (id, check_enabled, install, skipped_version, last_check_at)
                 VALUES (1, ?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET
                    check_enabled = excluded.check_enabled,
                    install = excluded.install,
                    skipped_version = excluded.skipped_version,
                    last_check_at = excluded.last_check_at",
                params![check, install, skipped, last],
            )
        })
        .await
    }
}
