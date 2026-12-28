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

/// Takes the file called `name` out of an installer archive into `dest_dir`, and nothing
/// else. The file is made executable.
pub(super) fn unpack_one_file(
    archive: &Path,
    format: ArchiveFormat,
    name: &Path,
    dest_dir: &Path,
) -> Result<(), RuntimeError> {
    let name = name
        .to_str()
        .ok_or_else(|| RuntimeError::message("installer file name is not UTF-8"))?;
    let staging = unpack_staging_dir(dest_dir)?;
    let options = installer_unpack_options().only_file(name);
    let result = archive::unpack(archive, format, &staging, &options)
        .map_err(RuntimeError::from)
        .and_then(|report| {
            if report.files == 0 || !staging.join(name).is_file() {
                return Err(RuntimeError::message(format!(
                    "the downloaded archive has no file `{name}`"
                )));
            }
            place_executable(&staging.join(name), &dest_dir.join(name))
        });
    let _ = fs::remove_dir_all(&staging);
    result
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn zip_with(path: &Path, names: &[&str]) {
        let mut writer = zip::ZipWriter::new(fs::File::create(path).expect("file"));
        for name in names {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .expect("start");
            writer.write_all(name.as_bytes()).expect("write");
        }
        writer.finish().expect("finish");
    }

    fn tar_gz_with(path: &Path, names: &[&str]) {
        let gz = flate2::write::GzEncoder::new(
            fs::File::create(path).expect("file"),
            flate2::Compression::fast(),
        );
        let mut builder = tar::Builder::new(gz);
        for name in names {
            let mut header = tar::Header::new_gnu();
            header.set_size(name.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append_data(&mut header, name, name.as_bytes())
                .expect("append");
        }
        builder
            .into_inner()
            .expect("tar")
            .finish()
            .expect("gzip");
    }

    #[test]
    fn takes_one_file_and_leaves_the_rest_in_the_archive() {
        let names = ["pkg/claude", "pkg/claude-agent-acp"];
        for format in [ArchiveFormat::Zip, ArchiveFormat::TarGz] {
            let root = tempfile::tempdir().expect("temp");
            let archive = root.path().join("release");
            match format {
                ArchiveFormat::Zip => zip_with(&archive, &names),
                _ => tar_gz_with(&archive, &names),
            }
            let dest = root.path().join("version");
            fs::create_dir(&dest).expect("dest");

            unpack_one_file(&archive, format, Path::new("claude-agent-acp"), &dest)
                .expect("unpack");

            let left: Vec<_> = fs::read_dir(&dest)
                .expect("read")
                .map(|entry| entry.expect("entry").file_name())
                .collect();
            assert_eq!(left, ["claude-agent-acp"], "{format:?}");
            assert_eq!(
                fs::read(dest.join("claude-agent-acp")).expect("bytes"),
                b"pkg/claude-agent-acp"
            );
            assert_eq!(fs::read_dir(root.path()).expect("root").count(), 2);
        }
    }

    #[test]
    fn an_archive_without_the_file_is_an_error() {
        let root = tempfile::tempdir().expect("temp");
        let archive = root.path().join("release.zip");
        zip_with(&archive, &["claude"]);
        let dest = root.path().join("version");
        fs::create_dir(&dest).expect("dest");

        let err = unpack_one_file(
            &archive,
            ArchiveFormat::Zip,
            Path::new("claude-agent-acp"),
            &dest,
        )
        .expect_err("missing");

        assert!(err.to_string().contains("claude-agent-acp"), "{err}");
        assert_eq!(fs::read_dir(&dest).expect("read").count(), 0);
    }
}
