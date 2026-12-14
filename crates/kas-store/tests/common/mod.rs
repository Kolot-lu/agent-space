//! Shared helpers for store migration integration tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use rusqlite::Connection;
use std::path::PathBuf;

/// Creates a uniquely named temp directory under the system temp path.
pub(crate) fn temp_dir(prefix: &str) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("{prefix}-{stamp}"));
    std::fs::create_dir_all(&dir).expect("temp");
    dir
}

/// Reads `PRAGMA user_version` from the database at `path`.
pub(crate) fn pragma_version(path: &std::path::Path) -> u32 {
    Connection::open(path)
        .expect("reopen")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("version")
}
