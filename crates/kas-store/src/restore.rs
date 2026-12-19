//! Apply a staged `restore-pending.db` over the live database at daemon start.

use crate::backup::{RESTORE_PENDING, backup_path, format_backup_name, vacuum_into};
use crate::error::StoreError;
use crate::migrations::SCHEMA_VERSION;
use kas_app::BackupReason;
use rusqlite::Connection;
use std::path::Path;
use std::time::SystemTime;

/// If `<data>/restore-pending.db` exists: backup current DB as `before-restore`,
/// remove wal/shm, rename pending over `kas.db`.
///
/// # Errors
/// I/O or SQLite failures while backing up or replacing the database file.
pub fn apply_pending_restore(data_dir: &Path) -> Result<bool, StoreError> {
    let pending = data_dir.join(RESTORE_PENDING);
    if !pending.is_file() {
        return Ok(false);
    }
    let db_path = data_dir.join("kas.db");
    if db_path.exists() {
        backup_before_restore(data_dir, &db_path)?;
    }
    remove_sidecar(&db_path, "-wal");
    remove_sidecar(&db_path, "-shm");
    if db_path.exists() {
        std::fs::remove_file(&db_path)?;
    }
    std::fs::rename(&pending, &db_path)?;
    Ok(true)
}

fn backup_before_restore(data_dir: &Path, db_path: &Path) -> Result<(), StoreError> {
    let name = format_backup_name(
        SystemTime::now(),
        BackupReason::BeforeRestore,
        read_user_version(db_path).unwrap_or(0),
    );
    let final_path = backup_path(data_dir, &name);
    let mut part = final_path.as_os_str().to_owned();
    part.push(".part");
    let part_path = std::path::PathBuf::from(part);
    if part_path.exists() {
        let _ = std::fs::remove_file(&part_path);
    }
    crate::vec_ext::register();
    match Connection::open(db_path) {
        Ok(conn) => {
            let version: u32 = conn
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .unwrap_or(0);
            if version > SCHEMA_VERSION {
                // Too new to open for VACUUM; plain file copy.
                drop(conn);
                std::fs::copy(db_path, &part_path)?;
            } else if vacuum_into(&conn, &part_path).is_err() {
                // Corrupt / non-SQLite file: fall back to a plain copy.
                drop(conn);
                std::fs::copy(db_path, &part_path)?;
            } else {
                drop(conn);
            }
        }
        Err(_) => {
            std::fs::copy(db_path, &part_path)?;
        }
    }
    std::fs::rename(&part_path, &final_path)?;
    Ok(())
}

fn read_user_version(db_path: &Path) -> Option<u32> {
    crate::vec_ext::register();
    let conn = Connection::open(db_path).ok()?;
    conn.pragma_query_value(None, "user_version", |row| row.get(0))
        .ok()
}

fn remove_sidecar(db_path: &Path, suffix: &str) {
    let mut path = db_path.as_os_str().to_owned();
    path.push(suffix);
    let path = std::path::PathBuf::from(path);
    let _ = std::fs::remove_file(path);
}
