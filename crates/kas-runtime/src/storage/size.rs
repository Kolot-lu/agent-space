//! Allocated size of one directory tree. Symlinks count as 0 and are not followed.

use crate::RuntimeError;
use std::fs::Metadata;
use std::path::Path;
use std::time::SystemTime;
use time::OffsetDateTime;

/// Allocated bytes of `path` (Unix `st_blocks * 512`; Windows file length).
pub(super) fn allocated_bytes(meta: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.blocks().saturating_mul(512)
    }
    #[cfg(not(unix))]
    {
        meta.len()
    }
}

/// Device id used to stay on one filesystem.
pub(super) fn device_id(meta: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.dev()
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        0
    }
}

/// Converts a filesystem timestamp to UTC, falling back to the Unix epoch.
pub(super) fn modified_at(meta: &Metadata) -> OffsetDateTime {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok())
        .and_then(|duration| {
            OffsetDateTime::from_unix_timestamp(i64::try_from(duration.as_secs()).ok()?).ok()
        })
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

/// Walks `root` without following symlinks and without leaving `device`.
pub(super) fn tree_bytes(root: &Path, device: u64) -> Result<(u64, OffsetDateTime), RuntimeError> {
    let meta = std::fs::symlink_metadata(root)
        .map_err(|source| RuntimeError::io(format!("stat {}", root.display()), source))?;
    if meta.file_type().is_symlink() {
        return Ok((0, modified_at(&meta)));
    }
    if device_id(&meta) != device {
        return Ok((0, modified_at(&meta)));
    }
    let mut bytes = allocated_bytes(&meta);
    let mut latest = modified_at(&meta);
    if meta.is_dir() {
        let entries = std::fs::read_dir(root)
            .map_err(|source| RuntimeError::io(format!("read {}", root.display()), source))?;
        for entry in entries {
            let entry = entry
                .map_err(|source| RuntimeError::io(format!("read {}", root.display()), source))?;
            let (child_bytes, child_time) = tree_bytes(&entry.path(), device)?;
            bytes = bytes.saturating_add(child_bytes);
            if child_time > latest {
                latest = child_time;
            }
        }
    }
    Ok((bytes, latest))
}
