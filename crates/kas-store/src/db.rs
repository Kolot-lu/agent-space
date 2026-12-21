//! Database open helpers and shared connection handle.

use crate::backup::{self, backup_before_migration};
use crate::error::StoreError;
use crate::migrations::{self, SCHEMA_VERSION};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// Shared SQLite connection used by repository adapters.
///
/// All rusqlite work runs inside [`tokio::task::spawn_blocking`] with this mutex.
#[derive(Clone)]
#[allow(clippy::struct_field_names)]
pub(crate) struct Db {
    conn: Arc<Mutex<Connection>>,
    data_dir: Option<PathBuf>,
    db_path: Option<PathBuf>,
}

impl Db {
    fn from_connection(
        mut conn: Connection,
        data_dir: Option<PathBuf>,
        db_path: Option<PathBuf>,
    ) -> Result<Self, StoreError> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let current: u32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if current > SCHEMA_VERSION {
            return Err(StoreError::SchemaTooNew {
                found: current,
                supported: SCHEMA_VERSION,
            });
        }
        if let (Some(data_dir), Some(_)) = (&data_dir, &db_path)
            && (0..SCHEMA_VERSION).contains(&current)
            && current > 0
        {
            backup_before_migration(&conn, data_dir, current)?;
        }
        migrations::to_latest(&mut conn)?;
        // V28 dropped derived chunk keys; their vectors live in per-model tables that SQL
        // cannot name, so clean them once when upgrading across it.
        if (1..crate::orphan_vectors::REPO_KEYS_VERSION).contains(&current) {
            crate::orphan_vectors::drop_orphan_vec_rows(&conn)?;
        }
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            data_dir,
            db_path,
        })
    }

    /// Opens (or creates) a file-backed database and runs migrations.
    pub(crate) fn open_path(path: &Path) -> Result<Self, StoreError> {
        crate::vec_ext::register();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let data_dir = path.parent().map(Path::to_path_buf);
        let conn = Connection::open(path)?;
        Self::from_connection(conn, data_dir, Some(path.to_path_buf()))
    }

    /// Opens an in-memory database and runs the same migrations.
    pub(crate) fn open_memory() -> Result<Self, StoreError> {
        crate::vec_ext::register();
        let conn = Connection::open_in_memory()?;
        Self::from_connection(conn, None, None)
    }

    /// Locks the connection for synchronous work inside `spawn_blocking`.
    pub(crate) fn lock(&self) -> Result<MutexGuard<'_, Connection>, StoreError> {
        self.conn
            .lock()
            .map_err(|_| StoreError::Internal("store connection mutex poisoned".into()))
    }

    /// Data directory when opened from a file path.
    pub(crate) fn data_dir(&self) -> Option<&Path> {
        self.data_dir.as_deref()
    }

    /// Database file path when opened from disk.
    pub(crate) fn db_path(&self) -> Option<&Path> {
        self.db_path.as_deref()
    }

    /// Ensures the backups directory exists for file-backed stores.
    pub(crate) fn ensure_backups_dir(&self) -> Result<(), StoreError> {
        if let Some(data_dir) = &self.data_dir {
            std::fs::create_dir_all(backup::backups_dir(data_dir))?;
        }
        Ok(())
    }
}
