//! Safe zip / tar extraction that rejects path escape.

use crate::RuntimeError;
use flate2::read::GzDecoder;
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};

/// Extracts a gzip-compressed tar archive from `archive` into `dest_dir`.
///
/// # Errors
/// Returns when the archive is corrupt or contains an escaping path.
pub(super) fn extract_tar_gz(archive: &Path, dest_dir: &Path) -> Result<(), RuntimeError> {
    let file = File::open(archive)
        .map_err(|source| RuntimeError::io(format!("open tar {}", archive.display()), source))?;
    let decoder = GzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);
    let entries = archive
        .entries()
        .map_err(|source| RuntimeError::message(format!("read tar: {source}")))?;
    for entry in entries {
        let mut entry =
            entry.map_err(|source| RuntimeError::message(format!("tar entry: {source}")))?;
        let path = entry
            .path()
            .map_err(|source| RuntimeError::message(format!("tar path: {source}")))?
            .into_owned();
        let target = safe_join(dest_dir, &path)?;
        if entry.header().entry_type().is_dir() {
            fs::create_dir_all(&target).map_err(|source| {
                RuntimeError::io(format!("create tar dir {}", target.display()), source)
            })?;
            continue;
        }
        if entry.header().entry_type().is_symlink() || entry.header().entry_type().is_hard_link() {
            return Err(RuntimeError::message(format!(
                "refusing tar link entry {}",
                path.display()
            )));
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|source| {
                RuntimeError::io(format!("create tar parent {}", parent.display()), source)
            })?;
        }
        let mut out = File::create(&target).map_err(|source| {
            RuntimeError::io(format!("create tar file {}", target.display()), source)
        })?;
        io::copy(&mut entry, &mut out).map_err(|source| {
            RuntimeError::io(format!("write tar file {}", target.display()), source)
        })?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if entry.header().mode().unwrap_or(0) & 0o111 != 0 {
                let mut perms =
                    out.metadata()
                        .map(|meta| meta.permissions())
                        .map_err(|source| {
                            RuntimeError::io(format!("stat {}", target.display()), source)
                        })?;
                perms.set_mode(0o755);
                fs::set_permissions(&target, perms).map_err(|source| {
                    RuntimeError::io(format!("chmod {}", target.display()), source)
                })?;
            }
        }
    }
    Ok(())
}

/// Extracts a zip archive from `archive` into `dest_dir`.
///
/// # Errors
/// Returns when the archive is corrupt or contains an escaping path.
pub(super) fn extract_zip(archive: &Path, dest_dir: &Path) -> Result<(), RuntimeError> {
    let file = File::open(archive)
        .map_err(|source| RuntimeError::io(format!("open zip {}", archive.display()), source))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|source| RuntimeError::message(format!("read zip: {source}")))?;
    for index in 0..archive.len() {
        let mut file = archive
            .by_index(index)
            .map_err(|source| RuntimeError::message(format!("zip entry: {source}")))?;
        let raw_name = file
            .name()
            .map_err(|source| RuntimeError::message(format!("zip entry name: {source}")))?;
        let name = file
            .enclosed_name()
            .ok_or_else(|| RuntimeError::message(format!("refusing zip path {raw_name}")))?;
        let target = safe_join(dest_dir, &name)?;
        if file.is_dir() {
            fs::create_dir_all(&target).map_err(|source| {
                RuntimeError::io(format!("create zip dir {}", target.display()), source)
            })?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|source| {
                RuntimeError::io(format!("create zip parent {}", parent.display()), source)
            })?;
        }
        let mut out = File::create(&target).map_err(|source| {
            RuntimeError::io(format!("create zip file {}", target.display()), source)
        })?;
        io::copy(&mut file, &mut out).map_err(|source| {
            RuntimeError::io(format!("write zip file {}", target.display()), source)
        })?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if file.unix_mode().unwrap_or(0) & 0o111 != 0 {
                let mut perms = fs::metadata(&target)
                    .map(|meta| meta.permissions())
                    .map_err(|source| {
                        RuntimeError::io(format!("stat {}", target.display()), source)
                    })?;
                perms.set_mode(0o755);
                fs::set_permissions(&target, perms).map_err(|source| {
                    RuntimeError::io(format!("chmod {}", target.display()), source)
                })?;
            }
        }
    }
    Ok(())
}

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

fn safe_join(base: &Path, relative: &Path) -> Result<PathBuf, RuntimeError> {
    if relative.is_absolute() {
        return Err(RuntimeError::message(format!(
            "refusing absolute archive path {}",
            relative.display()
        )));
    }
    let mut out = PathBuf::new();
    for component in relative.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(RuntimeError::message(format!(
                    "refusing escaping archive path {}",
                    relative.display()
                )));
            }
        }
    }
    let joined = base.join(&out);
    let base_canon = base.to_path_buf();
    if !joined.starts_with(&base_canon) {
        return Err(RuntimeError::message(format!(
            "refusing escaping archive path {}",
            relative.display()
        )));
    }
    Ok(joined)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::{extract_tar_gz, extract_zip, safe_join};
    use std::io::Write;
    use std::path::Path;

    #[test]
    fn rejects_parent_dir_in_join() {
        let err = safe_join(Path::new("/tmp/base"), Path::new("a/../b/../../etc/passwd"));
        assert!(err.is_err());
    }

    #[test]
    fn rejects_absolute_join() {
        let err = safe_join(Path::new("/tmp/base"), Path::new("/etc/passwd"));
        assert!(err.is_err());
    }

    #[test]
    fn zip_slip_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("evil.zip");
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("../evil", options).unwrap();
            zip.write_all(b"nope").unwrap();
            zip.finish().unwrap();
        }
        let err = extract_zip(&zip_path, dir.path());
        assert!(err.is_err(), "zip-slip must fail");
    }

    #[test]
    fn tar_parent_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let tar_path = dir.path().join("evil.tar.gz");
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        // Bypass `set_path` validation so we can assert our own unpack guard.
        header.as_gnu_mut().unwrap().name[..7].copy_from_slice(b"../evil");
        header.set_size(4);
        header.set_cksum();
        builder.append(&header, b"nope".as_slice()).unwrap();
        let tar_bytes = builder.into_inner().unwrap();
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        encoder.write_all(&tar_bytes).unwrap();
        let gz = encoder.finish().unwrap();
        std::fs::write(&tar_path, gz).unwrap();
        let err = extract_tar_gz(&tar_path, dir.path());
        assert!(err.is_err(), "tar .. must fail");
    }
}
