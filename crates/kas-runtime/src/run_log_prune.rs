//! Retention prune helpers for [`super::run_log::FileRunLogStore`].

use crate::run_log_io::iter_log_files;
use kas_app::{AppError, AppResult, RUN_LOG_MAX_PER_PROJECT};
use std::fs;
use std::path::Path;
use time::{Duration, OffsetDateTime};

pub(super) fn prune_project_dir(
    dir: &Path,
    now: OffsetDateTime,
    max_age: Duration,
) -> AppResult<u32> {
    let mut logs: Vec<_> = iter_log_files(dir)?
        .into_iter()
        .map(|(path, meta)| (path, modified_at(&meta), meta.len()))
        .collect();
    logs.sort_by_key(|(_, modified, _)| *modified);
    let mut removed = 0_u32;
    let keep_from = logs.len().saturating_sub(RUN_LOG_MAX_PER_PROJECT);
    for (index, (path, modified, _)) in logs.iter().enumerate() {
        let too_old = now - *modified >= max_age;
        let over_cap = index < keep_from;
        if !(too_old || over_cap) {
            continue;
        }
        let stem = path.file_stem().map(std::ffi::OsStr::to_os_string);
        if let Err(err) = fs::remove_file(path) {
            return Err(AppError::Runtime(format!(
                "remove {}: {err}",
                path.display()
            )));
        }
        if let Some(stem) = stem {
            let meta = path.with_file_name(format!("{}.meta", stem.to_string_lossy()));
            let _ = fs::remove_file(meta);
        }
        removed = removed.saturating_add(1);
    }
    Ok(removed)
}

pub(super) fn modified_at(meta: &fs::Metadata) -> OffsetDateTime {
    meta.modified()
        .ok()
        .and_then(|t| {
            let duration = t.duration_since(std::time::UNIX_EPOCH).ok()?;
            let secs = i64::try_from(duration.as_secs()).ok()?;
            OffsetDateTime::from_unix_timestamp(secs).ok()
        })
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
}
