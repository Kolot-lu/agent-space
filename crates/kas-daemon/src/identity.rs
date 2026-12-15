//! Process build identity: git label + executable mtime/size (captured once).

use std::path::Path;
use std::sync::OnceLock;
use std::time::UNIX_EPOCH;

/// Modification time and size of a binary on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExeMeta {
    /// `mtime` as Unix seconds.
    pub modified_unix_secs: u64,
    /// File length in bytes.
    pub len: u64,
}

/// Compile-time git short hash (or `unknown` / override via `KAS_BUILD_ID`).
#[must_use]
pub fn git_label() -> &'static str {
    env!("KAS_BUILD_ID")
}

/// Formats the identity string the UI and handshake compare.
///
/// Shape: `<git_label>+<mtime_secs>:<size>`; missing metadata uses `+unknown`.
#[must_use]
pub fn format_build_identity(git: &str, meta: Option<ExeMeta>) -> String {
    match meta {
        Some(meta) => format!("{git}+{}:{}", meta.modified_unix_secs, meta.len),
        None => format!("{git}+unknown"),
    }
}

/// Reads mtime and size for `path` (injectable source for tests).
#[must_use]
pub fn exe_meta_from_path(path: &Path) -> Option<ExeMeta> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let modified_unix_secs = modified.duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some(ExeMeta {
        modified_unix_secs,
        len: meta.len(),
    })
}

/// Metadata of the running executable, if available.
#[must_use]
pub fn current_exe_meta() -> Option<ExeMeta> {
    let path = std::env::current_exe().ok()?;
    exe_meta_from_path(&path)
}

/// Full process identity, captured once at first call from git label + current exe meta.
#[must_use]
pub fn process_identity() -> String {
    static IDENTITY: OnceLock<String> = OnceLock::new();
    IDENTITY
        .get_or_init(|| format_build_identity(git_label(), current_exe_meta()))
        .clone()
}

/// Package version plus process identity (`kas --version` / diagnostics).
#[must_use]
pub fn version_string() -> String {
    format!("{} ({})", env!("CARGO_PKG_VERSION"), process_identity())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn identity_changes_when_mtime_differs() {
        let git = "abc123";
        let a = format_build_identity(
            git,
            Some(ExeMeta {
                modified_unix_secs: 100,
                len: 50,
            }),
        );
        let b = format_build_identity(
            git,
            Some(ExeMeta {
                modified_unix_secs: 101,
                len: 50,
            }),
        );
        let same = format_build_identity(
            git,
            Some(ExeMeta {
                modified_unix_secs: 100,
                len: 50,
            }),
        );
        assert_ne!(a, b);
        assert_eq!(a, same);
        assert_eq!(a, "abc123+100:50");
    }

    #[test]
    fn identity_changes_when_size_differs() {
        let a = format_build_identity(
            "g",
            Some(ExeMeta {
                modified_unix_secs: 1,
                len: 10,
            }),
        );
        let b = format_build_identity(
            "g",
            Some(ExeMeta {
                modified_unix_secs: 1,
                len: 11,
            }),
        );
        assert_ne!(a, b);
    }

    #[test]
    fn missing_meta_uses_unknown_suffix() {
        assert_eq!(format_build_identity("g", None), "g+unknown");
    }

    #[test]
    fn exe_meta_from_path_reads_temp_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("kas-fake");
        fs::write(&path, b"hello").expect("write");
        let meta = exe_meta_from_path(&path).expect("meta");
        assert_eq!(meta.len, 5);
        let id = format_build_identity("test", Some(meta));
        assert_eq!(id, format!("test+{}:5", meta.modified_unix_secs));
        // Same path again → same identity.
        let again = exe_meta_from_path(&path).expect("meta again");
        assert_eq!(
            format_build_identity("test", Some(meta)),
            format_build_identity("test", Some(again))
        );
    }
}
