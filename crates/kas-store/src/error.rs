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
    /// Mutex poisoned or other internal store failure.
    #[error("{0}")]
    Internal(String),
}

impl From<StoreError> for AppError {
    fn from(value: StoreError) -> Self {
        AppError::Storage(value.to_string())
    }
}
