//! Locating the scripted `fake-acp-agent` binary used by the `fake` provider.

use std::path::{Path, PathBuf};

/// File name of the fake agent binary on this platform.
fn fake_binary_name() -> String {
    format!("fake-acp-agent{}", std::env::consts::EXE_SUFFIX)
}

/// Resolves `fake-acp-agent`: next to this executable, else the bare name (looked up on `PATH`).
#[must_use]
pub fn resolve_fake_binary() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let candidate = dir.join(fake_binary_name());
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from(fake_binary_name())
}

/// Whether `fake_bin` exists as given or, for a bare name, in a `PATH` directory.
///
/// A name without an extension also matches the platform executable suffix (`.exe` on Windows),
/// as the OS process launcher does.
pub(crate) fn fake_binary_available(fake_bin: &Path) -> bool {
    if exists_as_executable(fake_bin) {
        return true;
    }
    let Some(name) = fake_bin.file_name() else {
        return false;
    };
    std::env::var_os("PATH").is_some_and(|path_var| {
        std::env::split_paths(&path_var).any(|dir| exists_as_executable(&dir.join(name)))
    })
}

fn exists_as_executable(path: &Path) -> bool {
    executable_candidates(path)
        .iter()
        .any(|candidate| candidate.is_file())
}

/// `path` itself plus `path` with the platform executable extension when it has no extension.
fn executable_candidates(path: &Path) -> Vec<PathBuf> {
    let mut candidates = vec![path.to_path_buf()];
    let extension = std::env::consts::EXE_EXTENSION;
    if !extension.is_empty() && path.extension().is_none() {
        candidates.push(path.with_extension(extension));
    }
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_name_also_tries_the_platform_executable_extension() {
        let candidates = executable_candidates(Path::new("tool"));
        assert_eq!(candidates[0], PathBuf::from("tool"));
        let expected = if cfg!(windows) { 2 } else { 1 };
        assert_eq!(candidates.len(), expected);
    }

    #[test]
    fn name_with_extension_is_kept_as_is() {
        assert_eq!(
            executable_candidates(Path::new("tool.bin")),
            vec![PathBuf::from("tool.bin")]
        );
    }

    #[test]
    fn existing_file_without_extension_is_available() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("agent");
        std::fs::write(&path, b"").expect("write");
        assert!(fake_binary_available(&path));
        assert!(!fake_binary_available(&dir.path().join("missing")));
    }
}
