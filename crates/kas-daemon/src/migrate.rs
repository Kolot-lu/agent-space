//! One-shot move of daemon data from the pre-rename location into the new data dir.
//!
//! Pre-rename location (kept only here): `ProjectDirs::from("", "agent-space", "agent-space")`.

use std::io;
use std::path::{Path, PathBuf};

/// Pre-rename `directories` identity (qualifier empty, org + app both `agent-space`).
const LEGACY_ORG: &str = "agent-space";
const LEGACY_APP: &str = "agent-space";

/// Resolves the pre-rename data directory.
///
/// # Errors
/// Returns an error when the OS data directory cannot be resolved.
fn legacy_data_dir() -> anyhow::Result<PathBuf> {
    let dirs = directories::ProjectDirs::from("", LEGACY_ORG, LEGACY_APP)
        .ok_or_else(|| anyhow::anyhow!("could not resolve legacy project data directory"))?;
    Ok(dirs.data_dir().to_path_buf())
}

/// If `new_dir` is the default KAS data dir, move data from the pre-rename location when needed.
///
/// Behaviour:
/// - neither exists → no-op;
/// - only new exists → no-op;
/// - only old exists → rename (or copy+remove across devices), then log info;
/// - both exist → keep new, log a warning naming the old path (never merge or delete).
///
/// Skipped when `new_dir` is not the platform default (tests / `--data-dir`).
///
/// # Errors
/// Returns I/O errors from rename/copy/remove, or when legacy dirs cannot be resolved.
pub fn migrate_legacy_data_dir(new_dir: &Path) -> anyhow::Result<()> {
    let default_new = crate::config::default_data_dir()?;
    if new_dir != default_new {
        return Ok(());
    }
    migrate_between(&legacy_data_dir()?, new_dir)
}

fn migrate_between(old_dir: &Path, new_dir: &Path) -> anyhow::Result<()> {
    let old_exists = old_dir.exists();
    let new_exists = new_dir.exists();
    match (old_exists, new_exists) {
        (false, _) => Ok(()),
        (true, true) => {
            tracing::warn!(
                old = %old_dir.display(),
                new = %new_dir.display(),
                "both legacy and new data directories exist; using new, leaving legacy untouched"
            );
            Ok(())
        }
        (true, false) => {
            if let Some(parent) = new_dir.parent() {
                std::fs::create_dir_all(parent)?;
            }
            match std::fs::rename(old_dir, new_dir) {
                Ok(()) => {
                    tracing::info!(
                        from = %old_dir.display(),
                        to = %new_dir.display(),
                        "moved daemon data directory from pre-rename location"
                    );
                    Ok(())
                }
                Err(err) if is_cross_device(&err) => {
                    copy_dir_recursive(old_dir, new_dir)?;
                    std::fs::remove_dir_all(old_dir)?;
                    tracing::info!(
                        from = %old_dir.display(),
                        to = %new_dir.display(),
                        "copied daemon data directory from pre-rename location (cross-device)"
                    );
                    Ok(())
                }
                Err(err) => Err(err.into()),
            }
        }
    }
}

fn is_cross_device(err: &io::Error) -> bool {
    err.kind() == io::ErrorKind::CrossesDevices
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::migrate_between;
    use std::fs;

    fn write_marker(dir: &std::path::Path, name: &str, body: &str) {
        fs::create_dir_all(dir).expect("mkdir");
        fs::write(dir.join(name), body).expect("write");
    }

    #[test]
    fn neither_dir_is_noop() {
        let root = tempfile::tempdir().expect("temp");
        let old = root.path().join("old");
        let new = root.path().join("new");
        migrate_between(&old, &new).expect("migrate");
        assert!(!new.exists());
    }

    #[test]
    fn new_only_is_noop() {
        let root = tempfile::tempdir().expect("temp");
        let old = root.path().join("old");
        let new = root.path().join("new");
        write_marker(&new, "kas.db", "new");
        migrate_between(&old, &new).expect("migrate");
        assert_eq!(fs::read_to_string(new.join("kas.db")).expect("read"), "new");
    }

    #[test]
    fn old_only_moves_into_new() {
        let root = tempfile::tempdir().expect("temp");
        let old = root.path().join("old");
        let new = root.path().join("new");
        write_marker(&old, "kas.db", "legacy");
        migrate_between(&old, &new).expect("migrate");
        assert!(!old.exists());
        assert_eq!(
            fs::read_to_string(new.join("kas.db")).expect("read"),
            "legacy"
        );
    }

    #[test]
    fn both_keeps_new_and_leaves_old() {
        let root = tempfile::tempdir().expect("temp");
        let old = root.path().join("old");
        let new = root.path().join("new");
        write_marker(&old, "kas.db", "legacy");
        write_marker(&new, "kas.db", "current");
        migrate_between(&old, &new).expect("migrate");
        assert!(old.exists());
        assert_eq!(
            fs::read_to_string(new.join("kas.db")).expect("read"),
            "current"
        );
        assert_eq!(
            fs::read_to_string(old.join("kas.db")).expect("read"),
            "legacy"
        );
    }

    #[test]
    fn legacy_identity_matches_pre_rename_project_dirs() {
        let expected = directories::ProjectDirs::from("", super::LEGACY_ORG, super::LEGACY_APP)
            .expect("legacy dirs")
            .data_dir()
            .to_path_buf();
        let actual = super::legacy_data_dir().expect("legacy");
        assert_eq!(actual, expected);
    }
}
