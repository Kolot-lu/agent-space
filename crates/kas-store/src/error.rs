//! Store-layer errors mapped to [`kas_app::AppError`] at the boundary.

use kas_app::AppError;

/// Persistence failures inside `kas-store` before mapping to [`AppError`].
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// Underlying SQLite error.
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// JSON encode/decode failure for a domain field or payload.
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    /// I/O failure (creating parent directories, etc.).
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// Tokio task join failure around `spawn_blocking`.
    #[error("task join: {0}")]
    Join(#[from] tokio::task::JoinError),
    /// Database `user_version` is newer than this app supports; file left untouched.
    #[error("schema too new: found {found}, supported {supported}")]
    SchemaTooNew {
        /// `PRAGMA user_version` on the file.
        found: u32,
        /// [`crate::SCHEMA_VERSION`] of this build.
        supported: u32,
    },
    /// Mutex poisoned or other internal store failure.
    #[error("{0}")]
    Internal(String),
    /// The caller asked an operation to stop.
    #[error("cancelled")]
    Cancelled,
}

impl From<StoreError> for AppError {
    fn from(value: StoreError) -> Self {
        match value {
            StoreError::SchemaTooNew { found, supported } => AppError::Validation(format!(
                "This database was created by a newer Kolot Agent Space (schema {found}, this app supports {supported}). Update the app, or restore an older backup: kas backup list / kas backup restore <name>."
            )),
            StoreError::Cancelled => AppError::Cancelled("export cancelled".to_owned()),
            other => AppError::Storage(other.to_string()),
        }
    }
}
