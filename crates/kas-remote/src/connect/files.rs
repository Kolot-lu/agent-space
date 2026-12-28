//! Private files in the laptop data dir: atomic writes and the sidecar token.

use super::error::ConnectError;
use std::io::Write;
use std::path::{Path, PathBuf};

pub(crate) const DEVICES_FILE: &str = "devices.json";
pub(crate) const CLIENT_KEY_FILE: &str = "client.key";
pub(crate) const TOKEN_FILE: &str = "connect.token";

/// Writes `bytes` to `path` through a private temp file and a rename.
pub(crate) fn write_private_atomic(path: &Path, bytes: &[u8]) -> Result<(), ConnectError> {
    let temp = temp_path(path);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let write = || -> std::io::Result<()> {
        let mut file = options.open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&temp, path)
    };
    write().map_err(|source| {
        let _ = std::fs::remove_file(&temp);
        ConnectError::io("write a private file", source)
    })
}

fn temp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

/// Reads the token in `dir/name`, creating a random 32-byte hex token (mode 0600) on first use.
///
/// # Errors
/// Fails when the file cannot be read, written or made private.
pub fn load_or_create_token(dir: &Path, name: &str) -> Result<String, ConnectError> {
    let path = dir.join(name);
    match std::fs::read_to_string(&path) {
        Ok(text) if !text.trim().is_empty() => {
            // Other systems have no mode bits to tighten.
            #[cfg(unix)]
            restrict(&path)?;
            Ok(text.trim().to_owned())
        }
        Ok(_) => create_token(&path),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => create_token(&path),
        Err(err) => Err(ConnectError::io("read the token file", err)),
    }
}

fn create_token(path: &Path) -> Result<String, ConnectError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| crate::KeyError::Random)?;
    let token = hex::encode(bytes);
    write_private_atomic(path, token.as_bytes())?;
    Ok(token)
}

#[cfg(unix)]
fn restrict(path: &Path) -> Result<(), ConnectError> {
    use std::os::unix::fs::PermissionsExt;
    let io = |source| ConnectError::io("check the token file", source);
    let mode = std::fs::metadata(path).map_err(io)?.permissions().mode();
    if mode & 0o077 != 0 {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(io)?;
    }
    Ok(())
}

/// Test helper: the file exists and only its owner may touch it.
#[cfg(test)]
pub(crate) fn assert_private(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(path).expect("meta").permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{}", path.display());
    }
    #[cfg(not(unix))]
    assert!(path.is_file());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_is_created_once_private_and_stable() {
        let dir = tempfile::tempdir().expect("dir");
        let first = load_or_create_token(dir.path(), TOKEN_FILE).expect("create");
        assert_eq!(first.len(), 64);
        assert_eq!(
            first,
            load_or_create_token(dir.path(), TOKEN_FILE).expect("reload")
        );
        assert_private(&dir.path().join(TOKEN_FILE));
    }

    #[test]
    fn atomic_write_replaces_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("x.json");
        write_private_atomic(&path, b"one").expect("first");
        write_private_atomic(&path, b"two").expect("second");
        assert_eq!(std::fs::read(&path).expect("read"), b"two");
        assert!(!temp_path(&path).exists());
    }
}
