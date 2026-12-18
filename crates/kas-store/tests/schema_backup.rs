//! Schema-too-new refuse path and backup open/create checks.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::case_sensitive_file_extension_comparisons,
    clippy::manual_let_else
)]

mod common;

use kas_app::{BackupReason, BackupStore};
use kas_store::{SCHEMA_VERSION, StoreError};
use rusqlite::Connection;

#[test]
fn schema_too_new_leaves_file_byte_identical() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("kas.db");
    {
        let conn = Connection::open(&path).expect("create");
        conn.execute_batch("CREATE TABLE t (id INTEGER); INSERT INTO t VALUES (1);")
            .expect("seed");
        conn.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .expect("too new");
    }
    let before = std::fs::read(&path).expect("read before");
    let Err(err) = kas_store::Store::try_open(&path) else {
        panic!("must refuse");
    };
    match err {
        StoreError::SchemaTooNew { found, supported } => {
            assert_eq!(found, SCHEMA_VERSION + 1);
            assert_eq!(supported, SCHEMA_VERSION);
        }
        other => panic!("expected SchemaTooNew, got {other:?}"),
    }
    let after = std::fs::read(&path).expect("read after");
    assert_eq!(before, after, "DB bytes must be untouched");
}

#[test]
fn before_migration_backup_is_created_and_readable() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("kas.db");
    common::load_fixture_sql(&path, 8);
    assert_eq!(common::pragma_version(&path), 8);
    let _store = kas_store::open(&path).expect("migrate with backup");
    let backups = std::fs::read_dir(dir.path().join("backups")).expect("backups dir");
    let mut found = None;
    for entry in backups {
        let entry = entry.expect("entry");
        let name = entry.file_name().into_string().expect("utf8");
        if name.contains("before-migration") && name.ends_with(".db") {
            found = Some(entry.path());
            break;
        }
    }
    let backup = found.expect("before-migration backup");
    assert_eq!(common::pragma_version(&backup), 8);
    let conn = Connection::open(&backup).expect("open backup");
    let ok: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='settings_command_limits'",
            [],
            |row| row.get(0),
        )
        .expect("count");
    assert_eq!(ok, 1);
}

#[test]
fn backup_name_validation_rejects_traversal_and_bad_pattern() {
    use kas_store::validate_backup_name;
    assert!(validate_backup_name("../x.db").is_err());
    assert!(validate_backup_name("kas/evil.db").is_err());
    assert!(validate_backup_name("kas-20200101-000000-daily-v9.db.bak").is_err());
    assert!(validate_backup_name("kas-20200101-000000-nope-v9.db").is_err());
    let ok = validate_backup_name("kas-20200101-010203-daily-v9.db").expect("valid");
    assert_eq!(ok.schema_version, 9);
    assert_eq!(ok.reason.as_str(), "daily");
}

#[tokio::test]
async fn vacuum_backup_cleans_up_part_file() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("kas.db");
    let store = kas_store::open(&path).expect("open");
    let backups = store.backups().expect("adapter");
    let info = backups.create(BackupReason::Manual).await.expect("create");
    let part = dir
        .path()
        .join("backups")
        .join(format!("{}.part", info.name));
    assert!(!part.exists(), "leftover .part after successful backup");
    let final_path = dir.path().join("backups").join(&info.name);
    assert!(final_path.is_file());
}
