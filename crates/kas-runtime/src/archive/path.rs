//! Turns archive entry names into a relative path that cannot escape the destination.

use super::ArchiveError;
use std::path::{Component, Path, PathBuf};

/// Rejects absolute paths, `..`, roots, drive prefixes and empty names; drops `.`.
pub(crate) fn safe_relative(path: &Path) -> Result<PathBuf, ArchiveError> {
    let raw = path.as_os_str().to_string_lossy();
    if raw.is_empty() {
        return Err(escape(&raw));
    }
    let unified = raw.replace('\\', "/");
    if unified.starts_with('/') || has_drive_prefix(&unified) {
        return Err(escape(&raw));
    }
    let mut out = PathBuf::new();
    for part in unified.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || has_drive_prefix(part) {
            return Err(escape(&raw));
        }
        out.push(part);
    }
    if out.as_os_str().is_empty() {
        return Err(escape(&raw));
    }
    if path_has_escape_component(path) {
        return Err(escape(&raw));
    }
    Ok(out)
}

fn path_has_escape_component(path: &Path) -> bool {
    path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
}

fn has_drive_prefix(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn escape(path: &str) -> ArchiveError {
    ArchiveError::PathEscape {
        path: path.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::safe_relative;
    use std::path::Path;

    #[test]
    fn rejects_parent_dir() {
        let err = safe_relative(Path::new("a/../b/../../etc/passwd"));
        assert!(err.is_err());
    }

    #[test]
    fn rejects_absolute() {
        let err = safe_relative(Path::new("/etc/passwd"));
        assert!(err.is_err());
    }

    #[test]
    fn rejects_windows_drive() {
        assert!(safe_relative(Path::new(r"C:\x")).is_err());
        assert!(safe_relative(Path::new("C:/x")).is_err());
    }

    #[test]
    fn normalizes_dot_and_keeps_nested() {
        let path = safe_relative(Path::new("./a/./b.txt")).expect("safe");
        assert_eq!(path, Path::new("a/b.txt"));
    }
}
