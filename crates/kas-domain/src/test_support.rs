//! Shared helpers for unit and integration tests across workspace crates.

use std::path::{Path, PathBuf};

/// Platform-absolute path under the system temporary directory.
///
/// Prefer this over hard-coded Unix paths like `/tmp/…` in tests that call
/// [`crate::Project::set_root`] or otherwise require [`Path::is_absolute`] to
/// be true on every OS (a leading `/` is not absolute on Windows).
#[must_use]
pub fn abs_path(name: impl AsRef<Path>) -> PathBuf {
    std::env::temp_dir().join(name)
}
