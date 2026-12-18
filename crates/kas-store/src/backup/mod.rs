//! SQLite backup files under `<data>/backups/` (`VACUUM INTO` + rename).

mod names;
mod store;

pub use names::{BackupNameParts, RESTORE_PENDING, validate_backup_name, write_via_part};
pub use store::{OfflineBackupStore, SqliteBackupStore};

use crate::error::StoreError;
use kas_app::BackupReason;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const BACKUPS_DIR: &str = "backups";

/// Builds `<data>/backups` next to `kas.db`.
#[must_use]
pub fn backups_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(BACKUPS_DIR)
}

/// Absolute path of a named backup under `data_dir`.
#[must_use]
pub fn backup_path(data_dir: &Path, name: &str) -> PathBuf {
    backups_dir(data_dir).join(name)
}

/// Formats a backup file name for `reason` at `now` with `schema_version`.
#[must_use]
pub fn format_backup_name(now: SystemTime, reason: BackupReason, schema_version: u32) -> String {
    let secs = now.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (date, time) = utc_stamp(secs);
    format!("kas-{date}-{time}-{}-v{schema_version}.db", reason.as_str())
}

/// `VACUUM INTO` a consistent copy at `dest` (parent dirs created).
///
/// Vector tables (none yet): empty them in the backup copy when they exist.
pub(crate) fn vacuum_into(conn: &Connection, dest: &Path) -> Result<(), StoreError> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let dest_str = dest.to_str().ok_or_else(|| {
        StoreError::Internal(format!("backup path is not UTF-8: {}", dest.display()))
    })?;
    // Escape single quotes for the SQL string literal.
    let escaped = dest_str.replace('\'', "''");
    conn.execute_batch(&format!("VACUUM INTO '{escaped}'"))?;
    Ok(())
}

/// Writes a `before-migration` backup next to `db_path`, returning its file name.
pub(crate) fn backup_before_migration(
    conn: &Connection,
    data_dir: &Path,
    schema_version: u32,
) -> Result<String, StoreError> {
    let name = format_backup_name(
        SystemTime::now(),
        BackupReason::BeforeMigration,
        schema_version,
    );
    let final_path = backup_path(data_dir, &name);
    let part_path = final_path.with_extension("db.part");
    if part_path.exists() {
        let _ = std::fs::remove_file(&part_path);
    }
    vacuum_into(conn, &part_path)?;
    std::fs::rename(&part_path, &final_path)?;
    Ok(name)
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap
)]
fn utc_stamp(secs: u64) -> (String, String) {
    let days = i64::try_from(secs / 86_400).unwrap_or(i64::MAX);
    let tod = u32::try_from(secs % 86_400).unwrap_or(0);
    let (year, month, day) = civil_from_days(days);
    let hour = tod / 3600;
    let minute = (tod % 3600) / 60;
    let second = tod % 60;
    (
        format!("{year:04}{month:02}{day:02}"),
        format!("{hour:02}{minute:02}{second:02}"),
    )
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::many_single_char_names
)]
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097).cast_unsigned();
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe.cast_signed() + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (
        i32::try_from(y).unwrap_or(i32::MAX),
        u32::try_from(m).unwrap_or(0),
        u32::try_from(d).unwrap_or(0),
    )
}
