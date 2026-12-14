//! One binary resolution rule for launch and doctor.

use std::path::{Path, PathBuf};

/// Stored choice when that file exists, otherwise the existing resolution.
#[must_use]
pub(crate) fn resolve_chosen_or_existing(
    chosen: Option<&Path>,
    existing: Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(path) = chosen.filter(|path| path.is_file()) {
        return Some(path.to_path_buf());
    }
    existing.filter(|path| path.is_file())
}
