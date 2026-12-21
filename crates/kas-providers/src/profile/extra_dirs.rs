//! Extra working directories for ACP `session/new`, gated by the profile capability.

use super::ProviderProfile;
use std::path::PathBuf;

/// Absolute paths to send as ACP `session/new` `additionalDirectories` when supported.
///
/// Empty when the capability is off or `extra_dirs` is empty. Never passed as process argv.
#[must_use]
pub fn session_additional_directories(
    profile: &ProviderProfile,
    extra_dirs: &[PathBuf],
) -> Vec<PathBuf> {
    if !profile.capabilities().extra_dirs() || extra_dirs.is_empty() {
        return Vec::new();
    }
    extra_dirs.to_vec()
}
