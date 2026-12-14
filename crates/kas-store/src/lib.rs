//! SQLite persistence: repository port implementations and schema migrations.
//!
//! Implements repository ports against SQLite and owns schema migrations. All SQL stays here.
//! Other crates call through ports and never issue queries or hold connection types themselves.

mod codec;
mod db;
mod error;
mod event_log;
mod migrations;
mod repos;

pub use error::StoreError;
pub use event_log::SqliteEventLog;
pub use repos::{
    SqliteAgentRepo, SqliteIdentityUndoRepo, SqliteMessageRepo, SqliteModelCatalogRepo,
    SqlitePermissionRepo, SqliteProjectRepo, SqliteSettingsRepo, SqliteTaskRepo,
};

use crate::db::Db;
use kas_app::AppResult;
use std::path::Path;

/// Open SQLite store with migrations applied.
///
/// Repository handles obtained via [`Store::projects`] and friends share one connection
/// guarded by a mutex; all SQL runs on `spawn_blocking` worker threads.
#[derive(Clone)]
pub struct Store {
    db: Db,
}

impl Store {
    /// Opens (or creates) the database at `path`, creating parent directories as needed,
    /// then runs migrations.
    ///
    /// # Errors
    /// Returns [`kas_app::AppError::Storage`] on I/O, SQLite or migration failure.
    pub fn open(path: &Path) -> AppResult<Self> {
        Ok(Self {
            db: Db::open_path(path)?,
        })
    }

    /// Opens an in-memory database with the same migrations (for tests).
    ///
    /// # Errors
    /// Returns [`kas_app::AppError::Storage`] on SQLite or migration failure.
    pub fn open_in_memory() -> AppResult<Self> {
        Ok(Self {
            db: Db::open_memory()?,
        })
    }

    /// Project repository handle sharing this store's connection.
    #[must_use]
    pub fn projects(&self) -> SqliteProjectRepo {
        SqliteProjectRepo::new(self.db.clone())
    }

    /// One-step identity undo repository.
    #[must_use]
    pub fn identity_undo(&self) -> SqliteIdentityUndoRepo {
        SqliteIdentityUndoRepo::new(self.db.clone())
    }

    /// Agent repository handle sharing this store's connection.
    #[must_use]
    pub fn agents(&self) -> SqliteAgentRepo {
        SqliteAgentRepo::new(self.db.clone())
    }

    /// Task repository handle sharing this store's connection.
    #[must_use]
    pub fn tasks(&self) -> SqliteTaskRepo {
        SqliteTaskRepo::new(self.db.clone())
    }

    /// Message repository handle sharing this store's connection.
    #[must_use]
    pub fn messages(&self) -> SqliteMessageRepo {
        SqliteMessageRepo::new(self.db.clone())
    }

    /// Permission request repository handle sharing this store's connection.
    #[must_use]
    pub fn permissions(&self) -> SqlitePermissionRepo {
        SqlitePermissionRepo::new(self.db.clone())
    }

    /// Model settings repository handle sharing this store's connection.
    #[must_use]
    pub fn settings(&self) -> SqliteSettingsRepo {
        SqliteSettingsRepo::new(self.db.clone())
    }

    /// Discovered model catalog repository handle sharing this store's connection.
    #[must_use]
    pub fn model_catalogs(&self) -> SqliteModelCatalogRepo {
        SqliteModelCatalogRepo::new(self.db.clone())
    }

    /// Event log handle sharing this store's connection.
    #[must_use]
    pub fn event_log(&self) -> SqliteEventLog {
        SqliteEventLog::new(self.db.clone())
    }
}

/// Creates a file-backed [`Store`] at `path` (see [`Store::open`]).
///
/// # Errors
/// Returns [`kas_app::AppError::Storage`] on I/O, SQLite or migration failure.
pub fn open(path: &Path) -> AppResult<Store> {
    Store::open(path)
}

/// Creates an in-memory [`Store`] (see [`Store::open_in_memory`]).
///
/// # Errors
/// Returns [`kas_app::AppError::Storage`] on SQLite or migration failure.
pub fn open_in_memory() -> AppResult<Store> {
    Store::open_in_memory()
}
