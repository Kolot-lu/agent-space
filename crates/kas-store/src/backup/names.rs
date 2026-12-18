//! Backup file-name validation and atomic `.part` writes.

use crate::error::StoreError;
use kas_app::{AppError, AppResult, BackupReason};
use std::path::{Path, PathBuf};

/// Staged restore file name under the data directory.
pub const RESTORE_PENDING: &str = "restore-pending.db";

/// Parsed fields from a valid backup file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupNameParts {
    /// Exact file name.
    pub name: String,
    /// Creation reason.
    pub reason: BackupReason,
    /// Unix seconds derived from the UTC stamp in the name.
    pub created_at: i64,
    /// Schema version from the name.
    pub schema_version: u32,
}

/// Accepts only `kas-<YYYYMMDD>-<HHMMSS>-<reason>-v<schema>.db` (no paths).
///
/// # Errors
/// Returns [`AppError::Validation`] when the name does not match exactly.
pub fn validate_backup_name(name: &str) -> AppResult<BackupNameParts> {
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || Path::new(name).components().count() != 1
    {
        return Err(AppError::Validation(
            "backup name must be a plain file name matching kas-YYYYMMDD-HHMMSS-reason-vN.db"
                .into(),
        ));
    }
    let Some(stem) = name.strip_suffix(".db") else {
        return Err(validation());
    };
    let parts: Vec<&str> = stem.split('-').collect();
    // kas, YYYYMMDD, HHMMSS, reason... (may contain hyphens), vN
    if parts.len() < 5 || parts[0] != "kas" {
        return Err(validation());
    }
    let date = parts[1];
    let time = parts[2];
    if date.len() != 8 || !date.chars().all(|c| c.is_ascii_digit()) {
        return Err(validation());
    }
    if time.len() != 6 || !time.chars().all(|c| c.is_ascii_digit()) {
        return Err(validation());
    }
    let version_token = parts[parts.len() - 1];
    let Some(version_str) = version_token.strip_prefix('v') else {
        return Err(validation());
    };
    let schema_version: u32 = version_str.parse().map_err(|_| validation())?;
    let reason_token = parts[3..parts.len() - 1].join("-");
    let Some(reason) = BackupReason::parse(&reason_token) else {
        return Err(validation());
    };
    let created_at = parse_utc_stamp(date, time).ok_or_else(validation)?;
    Ok(BackupNameParts {
        name: name.to_owned(),
        reason,
        created_at,
        schema_version,
    })
}

/// Writes `bytes` to `final_path` via a sibling `.part` file then rename.
pub fn write_via_part(final_path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    with_part(final_path, |part| {
        std::fs::write(part, bytes).map_err(Into::into)
    })
}

/// Copies `src` to `final_path` via `.part` + rename.
pub(super) fn copy_via_part(src: &Path, final_path: &Path) -> Result<(), StoreError> {
    with_part(final_path, |part| {
        std::fs::copy(src, part).map(|_| ()).map_err(Into::into)
    })
}

fn with_part(
    final_path: &Path,
    write_part: impl FnOnce(&Path) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let part = part_path(final_path);
    if let Some(parent) = final_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if part.exists() {
        let _ = std::fs::remove_file(&part);
    }
    write_part(&part)?;
    std::fs::rename(&part, final_path)?;
    Ok(())
}

fn part_path(final_path: &Path) -> PathBuf {
    let mut part = final_path.as_os_str().to_owned();
    part.push(".part");
    PathBuf::from(part)
}

fn validation() -> AppError {
    AppError::Validation(
        "backup name must be a plain file name matching kas-YYYYMMDD-HHMMSS-reason-vN.db".into(),
    )
}

fn parse_utc_stamp(date: &str, time: &str) -> Option<i64> {
    let y: i32 = date.get(0..4)?.parse().ok()?;
    let m: u32 = date.get(4..6)?.parse().ok()?;
    let d: u32 = date.get(6..8)?.parse().ok()?;
    let hh: u32 = time.get(0..2)?.parse().ok()?;
    let mm: u32 = time.get(2..4)?.parse().ok()?;
    let ss: u32 = time.get(4..6)?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 59 {
        return None;
    }
    let days = days_from_civil(y, m, d);
    Some(days * 86_400 + i64::from(hh * 3600 + mm * 60 + ss))
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y);
    let m = i64::from(m);
    let d = i64::from(d);
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
