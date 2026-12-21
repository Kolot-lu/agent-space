//! SQLite-only review checks: the V27 migration on a V26 fixture.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use kas_store::LATEST;
use rusqlite::Connection;

#[test]
fn v27_applies_on_a_v26_database() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("review-v26.db");
    common::load_fixture_sql(&path, 26);
    assert_eq!(common::pragma_version(&path), 26);
    kas_store::open(&path).expect("migrate v26");
    assert_eq!(common::pragma_version(&path), LATEST);
    let conn = Connection::open(&path).expect("reopen");
    let present: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'task_reviews')",
            [],
            |row| row.get(0),
        )
        .expect("master");
    assert!(present, "missing table task_reviews");
}
