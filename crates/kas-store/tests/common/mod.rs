//! Shared helpers for store migration integration tests.
//!
//! Not every test binary uses every helper; that is expected for a shared support module.

#![allow(dead_code)]
#![allow(unused_imports)]
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod fixture_memory;
mod fixture_seed;
mod fixtures;
mod sample;

use rusqlite::Connection;
use std::path::PathBuf;

pub(crate) use fixture_seed::seed_representative_rows;
pub(crate) use fixtures::{
    build_versioned_db, dump_sql, fixture_path, load_fixture_sql, normalized_master,
    normalized_master_of_fresh_db, table_counts,
};
pub(crate) use sample::{sample_project, sample_task, sample_worker};

/// Creates a uniquely named temp directory under the system temp path.
#[allow(dead_code)]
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
    let _ = kas_store::Store::open_in_memory();
    Connection::open(path)
        .expect("reopen")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("version")
}
