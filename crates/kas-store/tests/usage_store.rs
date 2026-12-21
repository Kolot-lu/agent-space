//! SQLite-only usage checks: the V26 migration on a V25 fixture.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use kas_store::LATEST;
use rusqlite::Connection;

#[test]
fn v26_applies_on_a_v25_database() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("usage-v25.db");
    common::load_fixture_sql(&path, 25);
    assert_eq!(common::pragma_version(&path), 25);
    kas_store::open(&path).expect("migrate v25");
    assert_eq!(common::pragma_version(&path), LATEST);
    let conn = Connection::open(&path).expect("reopen");
    for name in ["usage_entries", "token_budgets", "budget_warnings"] {
        let present: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                [name],
                |row| row.get(0),
            )
            .expect("master");
        assert!(present, "missing table {name}");
    }
}
