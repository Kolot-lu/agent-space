//! Shared `sysinfo::System` construction for host and load sampling.

use sysinfo::System;

/// Creates a `System` or maps the `sysinfo` error to [`crate::RuntimeError`].
///
/// # Errors
/// Returns a message when `sysinfo` cannot initialize.
pub(super) fn new_system() -> Result<System, crate::RuntimeError> {
    System::new().map_err(|source| {
        crate::RuntimeError::message(format!("sysinfo System::new failed: {source}"))
    })
}
