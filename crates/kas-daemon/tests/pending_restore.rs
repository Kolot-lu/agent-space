//! Staged restore is applied at startup with a before-restore backup.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_store::{RESTORE_PENDING, apply_pending_restore, backups_dir};
use std::fs;
use std::path::Path;

#[test]
fn pending_restore_replaces_db_and_writes_before_restore_backup() {
    let dir = tempfile::tempdir().expect("temp");
    let data = dir.path();
    let db = data.join("kas.db");
    let pending = data.join(RESTORE_PENDING);
    fs::write(&db, b"old-db").expect("db");
    fs::write(format!("{}-wal", db.display()), b"wal").expect("wal");
    fs::write(format!("{}-shm", db.display()), b"shm").expect("shm");
    fs::write(&pending, b"restored-db").expect("pending");
    assert!(apply_pending_restore(data).expect("apply"));
    assert!(!pending.exists());
    assert!(!Path::new(&format!("{}-wal", db.display())).exists());
    assert!(!Path::new(&format!("{}-shm", db.display())).exists());
    assert_eq!(fs::read(&db).expect("read"), b"restored-db");
    let found = fs::read_dir(backups_dir(data))
        .expect("backups")
        .filter_map(Result::ok)
        .any(|e| e.file_name().to_string_lossy().contains("before-restore"));
    assert!(found, "expected before-restore backup");
}
