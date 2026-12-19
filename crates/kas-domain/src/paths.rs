//! Plain filesystem paths for storage and display.

use std::path::{Path, PathBuf};

/// Windows verbatim prefix (`\\?\`) produced by `canonicalize`.
const VERBATIM_PREFIX: &str = r"\\?\";
/// Verbatim UNC prefix (`\\?\UNC\`).
const VERBATIM_UNC_PREFIX: &str = r"\\?\UNC\";

/// Returns a path without a Windows verbatim prefix when that prefix is only
/// a drive or UNC marker.
///
/// `\\?\C:\...` becomes `C:\...`. `\\?\UNC\server\share\...` becomes
/// `\\server\share\...`. Other verbatim forms (for example `\\?\Volume{...}`)
/// and every non-verbatim path are returned unchanged. Pure string logic: no I/O.
#[must_use]
pub fn plain_path(path: &Path) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path.to_path_buf();
    };
    if let Some(plain) = strip_verbatim_drive(text) {
        return PathBuf::from(plain);
    }
    if let Some(plain) = strip_verbatim_unc(text) {
        return plain;
    }
    path.to_path_buf()
}

fn strip_verbatim_drive(text: &str) -> Option<&str> {
    let rest = text.strip_prefix(VERBATIM_PREFIX)?;
    let drive = rest.as_bytes().first().copied()?;
    let colon = rest.as_bytes().get(1).copied()?;
    (drive.is_ascii_alphabetic() && colon == b':').then_some(rest)
}

fn strip_verbatim_unc(text: &str) -> Option<PathBuf> {
    let rest = text.strip_prefix(VERBATIM_UNC_PREFIX)?;
    if rest.is_empty() {
        return None;
    }
    Some(PathBuf::from(format!(r"\\{rest}")))
}

#[cfg(test)]
mod tests {
    use super::plain_path;
    use std::path::PathBuf;

    #[test]
    fn strips_drive_verbatim_prefix() {
        let verbatim = PathBuf::from(r"\\?\C:\work\proj");
        assert_eq!(plain_path(&verbatim), PathBuf::from(r"C:\work\proj"));
    }

    #[test]
    fn strips_unc_verbatim_prefix() {
        let verbatim = PathBuf::from(r"\\?\UNC\server\share\proj");
        assert_eq!(plain_path(&verbatim), PathBuf::from(r"\\server\share\proj"));
    }

    #[test]
    fn leaves_other_verbatim_unchanged() {
        let volume = PathBuf::from(r"\\?\Volume{01234567-89ab-cdef-0123-456789abcdef}\proj");
        assert_eq!(plain_path(&volume), volume);
    }

    #[test]
    fn leaves_unix_and_plain_windows_unchanged() {
        let unix = PathBuf::from("/Volumes/Data/project");
        assert_eq!(plain_path(&unix), unix);
        let drive = PathBuf::from(r"C:\work\proj");
        assert_eq!(plain_path(&drive), drive);
        let unc = PathBuf::from(r"\\server\share\proj");
        assert_eq!(plain_path(&unc), unc);
    }
}
