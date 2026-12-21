//! Places a downloaded executable and merges an unpacked installer archive.

use crate::RuntimeError;
use crate::archive::{self, ArchiveFormat, LinkPolicy, UnpackOptions};
use std::fs;
use std::path::{Path, PathBuf};

/// Moves `src` to `dest` and marks the file executable on Unix.
pub(super) fn place_executable(src: &Path, dest: &Path) -> Result<(), RuntimeError> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|source| RuntimeError::io(format!("create {}", parent.display()), source))?;
    }
    if fs::rename(src, dest).is_err() {
        fs::copy(src, dest)
            .map_err(|source| RuntimeError::io(format!("copy {}", dest.display()), source))?;
        let _ = fs::remove_file(src);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(dest)
            .map(|meta| meta.permissions())
            .map_err(|source| RuntimeError::io(format!("stat {}", dest.display()), source))?;
        perms.set_mode(0o755);
        fs::set_permissions(dest, perms)
            .map_err(|source| RuntimeError::io(format!("chmod {}", dest.display()), source))?;
    }
    Ok(())
}

/// Unpacks an installer archive into an existing directory via a sibling staging dir.
pub(super) fn unpack_archive(
    archive: &Path,
    format: ArchiveFormat,
    dest_dir: &Path,
) -> Result<(), RuntimeError> {
    let staging = unpack_staging_dir(dest_dir)?;
    let result = archive::unpack(archive, format, &staging, &installer_unpack_options())
        .map_err(RuntimeError::from);
    match result {
        Ok(_) => {
            let moved = move_unpacked_entries(&staging, dest_dir);
            let _ = fs::remove_dir_all(&staging);
            moved
        }
        Err(err) => {
            let _ = fs::remove_dir_all(&staging);
            Err(err)
        }
    }
}

fn installer_unpack_options() -> UnpackOptions {
    UnpackOptions::default()
        .max_total_bytes(4 * 1024 * 1024 * 1024)
        .max_entry_bytes(2 * 1024 * 1024 * 1024)
        .max_ratio(1000)
        .links(LinkPolicy::Refuse)
}

/// Creates a sibling directory that does not exist yet, for `archive::unpack`.
fn unpack_staging_dir(dest_dir: &Path) -> Result<PathBuf, RuntimeError> {
    let parent = dest_dir.parent().unwrap_or(dest_dir);
    let mut bytes = [0_u8; 8];
    getrandom::fill(&mut bytes)
        .map_err(|err| RuntimeError::message(format!("unpack staging suffix: {err}")))?;
    Ok(parent.join(format!(".unpack-{}", hex::encode(bytes))))
}

/// Moves unpacked installer files from `from` into the existing `to` directory.
fn move_unpacked_entries(from: &Path, to: &Path) -> Result<(), RuntimeError> {
    let entries = fs::read_dir(from)
        .map_err(|source| RuntimeError::io(format!("read {}", from.display()), source))?;
    for entry in entries {
        let entry =
            entry.map_err(|source| RuntimeError::io(format!("read {}", from.display()), source))?;
        let dest = to.join(entry.file_name());
        fs::rename(entry.path(), &dest).map_err(|source| {
            RuntimeError::io(format!("move unpacked {}", dest.display()), source)
        })?;
    }
    Ok(())
}
