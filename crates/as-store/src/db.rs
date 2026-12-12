//! Database open helpers and shared connection handle.

use crate::error::StoreError;
use crate::migrations;
use as_app::AppResult;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// Shared SQLite connection used by repository adapters.
///
/// All rusqlite work runs inside [`tokio::task::spawn_blocking`] with this mutex.
#[derive(Clone)]
pub(crate) struct Db {
    conn: Arc<Mutex<Connection>>,
}

impl Db {
    fn from_connection(mut conn: Connection) -> Result<Self, StoreError> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        migrations::to_latest(&mut conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Opens (or creates) a file-backed database and runs migrations.
    pub(crate) fn open_path(path: &Path) -> Result<Self, StoreError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::from_connection(conn)
    }

    /// Opens an in-memory database and runs the same migrations.
    pub(crate) fn open_memory() -> Result<Self, StoreError> {
        let conn = Connection::open_in_memory()?;
        Self::from_connection(conn)
    }

    /// Locks the connection for synchronous work inside `spawn_blocking`.
    pub(crate) fn lock(&self) -> Result<MutexGuard<'_, Connection>, StoreError> {
        self.conn
            .lock()
            .map_err(|_| StoreError::Internal("store connection mutex poisoned".into()))
    }
}

/// Default on-disk database path: `<data_dir>/agent-space/agent-space.db`.
///
/// Resolved via [`directories::ProjectDirs`] with empty qualifier, organization
/// `agent-space`, and application `agent-space` (so the data directory itself is
/// named `agent-space`).
///
/// # Errors
/// Returns [`as_app::AppError::Storage`] when the platform data directory cannot
/// be determined.
pub fn default_db_path() -> AppResult<PathBuf> {
    let dirs = directories::ProjectDirs::from("", "agent-space", "agent-space")
        .ok_or_else(|| StoreError::Internal("could not resolve project data directory".into()))?;
    Ok(dirs.data_dir().join("agent-space.db"))
}
