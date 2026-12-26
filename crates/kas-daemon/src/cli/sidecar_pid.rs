//! The sidecar's process id in its data directory, so `kas stop` can ask it to exit.

use std::path::Path;

/// File name under the sidecar's data directory.
pub(super) const SIDECAR_PID_FILE: &str = "connect.pid";

/// Records the running sidecar's pid; a failure only costs `kas stop` its shortcut.
pub(super) fn write(data_dir: &Path) {
    if let Err(err) = std::fs::write(
        data_dir.join(SIDECAR_PID_FILE),
        std::process::id().to_string(),
    ) {
        tracing::warn!(%err, "could not record the sidecar pid");
    }
}

/// The recorded pid, if any.
pub(super) fn read(data_dir: &Path) -> Option<u32> {
    std::fs::read_to_string(data_dir.join(SIDECAR_PID_FILE))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Removes the record when the sidecar ends.
pub(super) fn remove(data_dir: &Path) {
    let _ = std::fs::remove_file(data_dir.join(SIDECAR_PID_FILE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_holds_this_process_until_removed() {
        let dir = tempfile::tempdir().expect("dir");
        assert_eq!(read(dir.path()), None);
        write(dir.path());
        assert_eq!(read(dir.path()), Some(std::process::id()));
        remove(dir.path());
        assert_eq!(read(dir.path()), None);
    }
}
