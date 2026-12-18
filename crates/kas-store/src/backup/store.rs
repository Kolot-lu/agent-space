//! [`BackupStore`] adapter over a live SQLite connection and the backups folder.

use super::names::{RESTORE_PENDING, copy_via_part, validate_backup_name};
use super::{backup_path, backups_dir, format_backup_name, vacuum_into};
use crate::db::Db;
use crate::error::StoreError;
use crate::migrations::SCHEMA_VERSION;
use crate::repos::blocking;
use kas_app::{AppError, AppResult, BackupInfo, BackupReason, BackupStore};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// File-backed backup adapter sharing the store connection for `VACUUM INTO`.
#[derive(Clone)]
pub struct SqliteBackupStore {
    db: Db,
    data_dir: PathBuf,
    db_path: PathBuf,
}

impl SqliteBackupStore {
    /// Builds an adapter rooted at `data_dir` with live `db` for creates.
    #[must_use]
    pub(crate) fn new(db: Db, data_dir: PathBuf, db_path: PathBuf) -> Self {
        Self {
            db,
            data_dir,
            db_path,
        }
    }

    /// Offline helper: list / delete / stage without a live connection.
    #[must_use]
    pub fn offline(data_dir: PathBuf) -> OfflineBackupStore {
        let db_path = data_dir.join("kas.db");
        OfflineBackupStore { data_dir, db_path }
    }
}

/// Backup operations that only need the filesystem (CLI without a daemon).
pub struct OfflineBackupStore {
    data_dir: PathBuf,
    db_path: PathBuf,
}

impl OfflineBackupStore {
    /// Lists backups under the data directory.
    ///
    /// # Errors
    /// I/O failures become [`AppError::Storage`].
    pub fn list(&self) -> AppResult<Vec<BackupInfo>> {
        list_backups(&self.data_dir)
    }

    /// Stages `name` as `restore-pending.db`.
    ///
    /// # Errors
    /// Validation / not-found / I/O.
    pub fn stage_restore(&self, name: &str) -> AppResult<()> {
        stage_restore_file(&self.data_dir, name)
    }

    /// Absolute data directory.
    #[must_use]
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Absolute database path.
    #[must_use]
    pub fn db_path(&self) -> &Path {
        &self.db_path
    }
}

#[async_trait::async_trait]
impl BackupStore for SqliteBackupStore {
    async fn create(&self, reason: BackupReason) -> AppResult<BackupInfo> {
        let data_dir = self.data_dir.clone();
        let name = format_backup_name(SystemTime::now(), reason, SCHEMA_VERSION);
        let final_path = backup_path(&data_dir, &name);
        let part_path = {
            let mut p = final_path.as_os_str().to_owned();
            p.push(".part");
            PathBuf::from(p)
        };
        let rename_to = final_path.clone();
        blocking(&self.db, move |conn| {
            if part_path.exists() {
                let _ = std::fs::remove_file(&part_path);
            }
            vacuum_into(conn, &part_path).map_err(AppError::from)?;
            std::fs::rename(&part_path, &rename_to).map_err(StoreError::from)?;
            Ok(())
        })
        .await?;
        let size_bytes = std::fs::metadata(&final_path)
            .map(|m| m.len())
            .map_err(StoreError::from)?;
        let parts = validate_backup_name(&name)?;
        Ok(BackupInfo {
            name,
            reason: parts.reason,
            created_at: parts.created_at,
            size_bytes,
            schema_version: parts.schema_version,
            compatible: parts.schema_version <= SCHEMA_VERSION,
        })
    }

    async fn list(&self) -> AppResult<Vec<BackupInfo>> {
        let data_dir = self.data_dir.clone();
        tokio::task::spawn_blocking(move || list_backups(&data_dir))
            .await
            .map_err(StoreError::from)?
    }

    async fn delete(&self, name: &str) -> AppResult<()> {
        let parts = validate_backup_name(name)?;
        let path = backup_path(&self.data_dir, &parts.name);
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Err(AppError::NotFound {
                entity: "backup",
                id: parts.name,
            }),
            Err(err) => Err(StoreError::from(err).into()),
        }
    }

    async fn stage_restore(&self, name: &str) -> AppResult<()> {
        let data_dir = self.data_dir.clone();
        let name = name.to_owned();
        tokio::task::spawn_blocking(move || stage_restore_file(&data_dir, &name))
            .await
            .map_err(StoreError::from)?
    }

    fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    fn db_path(&self) -> &Path {
        &self.db_path
    }
}

fn list_backups(data_dir: &Path) -> AppResult<Vec<BackupInfo>> {
    let dir = backups_dir(data_dir);
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(StoreError::from)? {
        let entry = entry.map_err(StoreError::from)?;
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        if std::path::Path::new(name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("part"))
        {
            continue;
        }
        let Ok(parts) = validate_backup_name(name) else {
            continue;
        };
        let size_bytes = entry.metadata().map_or(0, |m| m.len());
        items.push(BackupInfo {
            name: parts.name,
            reason: parts.reason,
            created_at: parts.created_at,
            size_bytes,
            schema_version: parts.schema_version,
            compatible: parts.schema_version <= SCHEMA_VERSION,
        });
    }
    items.sort_by_key(|item| std::cmp::Reverse(item.created_at));
    Ok(items)
}

fn stage_restore_file(data_dir: &Path, name: &str) -> AppResult<()> {
    let parts = validate_backup_name(name)?;
    let src = backup_path(data_dir, &parts.name);
    if !src.is_file() {
        return Err(AppError::NotFound {
            entity: "backup",
            id: parts.name,
        });
    }
    let dest = data_dir.join(RESTORE_PENDING);
    copy_via_part(&src, &dest).map_err(AppError::from)?;
    Ok(())
}
