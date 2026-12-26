//! The "keep running without an app" choice across the update restart: written right before the
//! daemon restarts, consumed by the next start.

use std::path::Path;

/// File name under the data directory.
const KEEP_RUNNING_FILE: &str = "keep-running";

/// Remembers `keep` for the next start (a file when set, none when not).
pub fn save(data_dir: &Path, keep: bool) {
    let path = data_dir.join(KEEP_RUNNING_FILE);
    let result = if keep {
        std::fs::write(&path, b"1")
    } else {
        match std::fs::remove_file(&path) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err),
            _ => Ok(()),
        }
    };
    if let Err(err) = result {
        tracing::warn!(%err, "could not record the keep-running choice");
    }
}

/// Whether the previous run asked to keep running; the record is consumed.
#[must_use]
pub fn take(data_dir: &Path) -> bool {
    std::fs::remove_file(data_dir.join(KEEP_RUNNING_FILE)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_survives_one_restart_only() {
        let dir = tempfile::tempdir().expect("dir");
        assert!(!take(dir.path()));
        save(dir.path(), true);
        assert!(take(dir.path()));
        assert!(!take(dir.path()), "consumed by the start that read it");
    }

    #[test]
    fn saving_false_clears_an_earlier_record() {
        let dir = tempfile::tempdir().expect("dir");
        save(dir.path(), true);
        save(dir.path(), false);
        assert!(!take(dir.path()));
    }
}
