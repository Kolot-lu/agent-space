//! Safe removal of a path strictly under a zone root. Symlinks are not followed.

use super::size::tree_bytes;
use crate::RuntimeError;
use kas_app::{AppError, AppResult};
use std::path::Path;

pub(super) fn remove_under(zone: &Path, target: &Path) -> AppResult<u64> {
    let zone = std::fs::canonicalize(zone).map_err(|source| {
        AppError::from(RuntimeError::io(
            format!("canonicalize zone {}", zone.display()),
            source,
        ))
    })?;
    let meta = std::fs::symlink_metadata(target).map_err(|source| {
        AppError::from(RuntimeError::io(
            format!("stat {}", target.display()),
            source,
        ))
    })?;
    if meta.file_type().is_symlink() {
        ensure_parent_under(&zone, target)?;
        std::fs::remove_file(target).map_err(|source| {
            AppError::from(RuntimeError::io(
                format!("remove symlink {}", target.display()),
                source,
            ))
        })?;
        return Ok(0);
    }
    let canonical = std::fs::canonicalize(target).map_err(|source| {
        AppError::from(RuntimeError::io(
            format!("canonicalize {}", target.display()),
            source,
        ))
    })?;
    if canonical == zone || !canonical.starts_with(&zone) {
        return Err(AppError::Validation(format!(
            "refusing to remove path outside {}: {}",
            zone.display(),
            target.display()
        )));
    }
    let device = super::size::device_id(&meta);
    let (bytes, _) = tree_bytes(&canonical, device).map_err(AppError::from)?;
    remove_path(&canonical).map_err(AppError::from)?;
    Ok(bytes)
}

fn ensure_parent_under(zone: &Path, target: &Path) -> AppResult<()> {
    let parent = target
        .parent()
        .ok_or_else(|| AppError::Validation(format!("path has no parent: {}", target.display())))?;
    let parent = std::fs::canonicalize(parent).map_err(|source| {
        AppError::from(RuntimeError::io(
            format!("canonicalize {}", parent.display()),
            source,
        ))
    })?;
    if parent != *zone && !parent.starts_with(zone) {
        return Err(AppError::Validation(format!(
            "refusing to remove path outside {}: {}",
            zone.display(),
            target.display()
        )));
    }
    Ok(())
}

fn remove_path(path: &Path) -> Result<(), RuntimeError> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|source| RuntimeError::io(format!("stat {}", path.display()), source))?;
    if meta.is_dir() {
        std::fs::remove_dir_all(path)
            .map_err(|source| RuntimeError::io(format!("remove {}", path.display()), source))?;
    } else {
        std::fs::remove_file(path)
            .map_err(|source| RuntimeError::io(format!("remove {}", path.display()), source))?;
    }
    Ok(())
}
