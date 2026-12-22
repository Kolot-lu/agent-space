//! Unpack a stored attachment archive into `<attachments>/unpacked/<id>/`.

use crate::archive::{self, ArchiveError, ArchiveFormat, SkipReason, UnpackOptions};
use kas_app::{AppError, AppResult, UnpackSummary};
use std::path::Path;

const NOT_ARCHIVE: &str = "Not an archive (zip, tar or tar.gz)";
const UNPACKING_NOW: &str = "This attachment is being unpacked right now; try again in a moment.";

pub(crate) fn unpack_blocking(archive_path: &Path, dest: &Path) -> AppResult<UnpackSummary> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|err| {
            AppError::Runtime(format!("create unpack parent {}: {err}", parent.display()))
        })?;
    }
    let format = detect_format(archive_path)?;
    let report = archive::unpack(archive_path, format, dest, &UnpackOptions::default())
        .map_err(map_archive_error)?;
    Ok(UnpackSummary {
        files: report.files,
        dirs: report.dirs,
        bytes: report.bytes,
        skipped: report
            .skipped
            .into_iter()
            .map(|entry| format!("{} ({})", entry.path, skip_label(entry.reason)))
            .collect(),
    })
}

fn detect_format(archive_path: &Path) -> AppResult<ArchiveFormat> {
    match ArchiveFormat::detect(archive_path) {
        Ok(Some(format)) => Ok(format),
        Ok(None) => Err(AppError::Validation(NOT_ARCHIVE.into())),
        Err(err) => Err(map_archive_error(err)),
    }
}

pub(crate) fn map_archive_error(err: ArchiveError) -> AppError {
    match err {
        ArchiveError::Io { context, source } => AppError::Runtime(format!("{context}: {source}")),
        ArchiveError::DestinationExists { .. } => AppError::Validation(UNPACKING_NOW.into()),
        other => AppError::Validation(format!("Archive refused: {other}")),
    }
}

fn skip_label(reason: SkipReason) -> &'static str {
    match reason {
        SkipReason::Symlink => "symlink",
        SkipReason::HardLink => "hard link",
        SkipReason::Device => "device",
        SkipReason::Fifo => "fifo",
        SkipReason::Other => "other",
    }
}
