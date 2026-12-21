//! Safe zip / tar / tar.gz extraction with path, link and size guards.
//!
//! Extraction streams every entry, writes into a sibling temporary directory and
//! renames that directory onto `dest` only after the whole archive succeeds.

mod error;
mod format;
mod limits;
mod path;
mod tar;
mod zip;

pub use error::ArchiveError;
pub use format::ArchiveFormat;
pub use limits::{LinkPolicy, SkipReason, SkippedEntry, UnpackOptions, UnpackReport};

use limits::ExtractState;
use std::fs;
use std::path::{Path, PathBuf};

/// Extracts `archive` into `dest`, which must not exist yet.
///
/// # Errors
/// Returns path, link, size, format or I/O failures. On any error the temporary
/// directory is removed and `dest` is left absent.
pub fn unpack(
    archive: &Path,
    format: ArchiveFormat,
    dest: &Path,
    options: &UnpackOptions,
) -> Result<UnpackReport, ArchiveError> {
    if dest.exists() {
        return Err(ArchiveError::DestinationExists {
            path: dest.to_path_buf(),
        });
    }
    let archive_size = fs::metadata(archive)
        .map_err(|source| ArchiveError::io(format!("stat {}", archive.display()), source))?
        .len();
    let partial = create_partial_dir(dest)?;
    match unpack_into(archive, format, &partial, options, archive_size) {
        Ok(report) => finish_partial(&partial, dest, report),
        Err(err) => {
            let _ = fs::remove_dir_all(&partial);
            Err(err)
        }
    }
}

fn unpack_into(
    archive: &Path,
    format: ArchiveFormat,
    partial: &Path,
    options: &UnpackOptions,
    archive_size: u64,
) -> Result<UnpackReport, ArchiveError> {
    let mut state = ExtractState::new(partial, options, archive_size);
    match format {
        ArchiveFormat::Zip => zip::extract_zip(archive, &mut state)?,
        ArchiveFormat::Tar | ArchiveFormat::TarGz => tar::extract_tar(archive, format, &mut state)?,
    }
    Ok(state.finish())
}

fn finish_partial(
    partial: &Path,
    dest: &Path,
    report: UnpackReport,
) -> Result<UnpackReport, ArchiveError> {
    if dest.exists() {
        let _ = fs::remove_dir_all(partial);
        return Err(ArchiveError::DestinationExists {
            path: dest.to_path_buf(),
        });
    }
    fs::rename(partial, dest).map_err(|source| {
        let _ = fs::remove_dir_all(partial);
        ArchiveError::io(
            format!("rename {} to {}", partial.display(), dest.display()),
            source,
        )
    })?;
    Ok(report)
}

fn create_partial_dir(dest: &Path) -> Result<PathBuf, ArchiveError> {
    let parent = dest
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = dest.file_name().ok_or_else(|| {
        ArchiveError::io(
            format!("unpack destination {}", dest.display()),
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "missing file name"),
        )
    })?;
    for _ in 0..8 {
        let partial = parent.join(format!(
            "{}.partial-{}",
            name.to_string_lossy(),
            random_suffix()?
        ));
        if partial.exists() {
            continue;
        }
        fs::create_dir(&partial)
            .map_err(|source| ArchiveError::io(format!("create {}", partial.display()), source))?;
        return Ok(partial);
    }
    Err(ArchiveError::io(
        format!("create partial dir for {}", dest.display()),
        std::io::Error::new(std::io::ErrorKind::AlreadyExists, "partial dir collision"),
    ))
}

fn random_suffix() -> Result<String, ArchiveError> {
    let mut bytes = [0_u8; 8];
    getrandom::fill(&mut bytes).map_err(|err| {
        ArchiveError::io(
            "generate partial suffix",
            std::io::Error::other(err.to_string()),
        )
    })?;
    Ok(hex::encode(bytes))
}
