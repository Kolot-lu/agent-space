//! Archive format detection from magic bytes, then from the file extension.

use super::ArchiveError;
use std::fs::File;
use std::io::Read;
use std::path::Path;

const MAGIC_LEN: usize = 262;
const ZIP_LOCAL: &[u8] = b"PK\x03\x04";
const ZIP_EMPTY: &[u8] = b"PK\x05\x06";
const GZIP: &[u8] = &[0x1f, 0x8b];
const USTAR_OFFSET: usize = 257;
const USTAR: &[u8] = b"ustar";

/// Supported archive kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveFormat {
    /// ZIP container.
    Zip,
    /// Uncompressed tar.
    Tar,
    /// gzip-compressed tar (`.tar.gz` / `.tgz`).
    TarGz,
}

impl ArchiveFormat {
    /// Identifies the format by magic bytes first, then by file extension.
    ///
    /// Returns `Ok(None)` when neither the header nor the name matches a supported kind.
    ///
    /// # Errors
    /// Returns [`ArchiveError::Io`] when the file cannot be opened or read.
    pub fn detect(path: &Path) -> Result<Option<Self>, ArchiveError> {
        let mut file = File::open(path)
            .map_err(|source| ArchiveError::io(format!("open {}", path.display()), source))?;
        let mut buf = [0_u8; MAGIC_LEN];
        let read = file
            .read(&mut buf)
            .map_err(|source| ArchiveError::io(format!("read {}", path.display()), source))?;
        if let Some(format) = from_magic(&buf[..read]) {
            return Ok(Some(format));
        }
        Ok(from_extension(path))
    }
}

fn from_magic(bytes: &[u8]) -> Option<ArchiveFormat> {
    if bytes.starts_with(ZIP_LOCAL) || bytes.starts_with(ZIP_EMPTY) {
        return Some(ArchiveFormat::Zip);
    }
    if bytes.starts_with(GZIP) {
        return Some(ArchiveFormat::TarGz);
    }
    if bytes.len() >= USTAR_OFFSET + USTAR.len()
        && bytes[USTAR_OFFSET..USTAR_OFFSET + USTAR.len()] == *USTAR
    {
        return Some(ArchiveFormat::Tar);
    }
    None
}

fn from_extension(path: &Path) -> Option<ArchiveFormat> {
    let name = path.file_name()?.to_str()?;
    if has_suffix(name, ".tar.gz") || has_ext(path, "tgz") {
        Some(ArchiveFormat::TarGz)
    } else if has_ext(path, "tar") {
        Some(ArchiveFormat::Tar)
    } else if has_ext(path, "zip") {
        Some(ArchiveFormat::Zip)
    } else {
        None
    }
}

fn has_suffix(name: &str, suffix: &str) -> bool {
    name.len() >= suffix.len() && name[name.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

fn has_ext(path: &Path, ext: &str) -> bool {
    path.extension()
        .is_some_and(|value| value.eq_ignore_ascii_case(ext))
}
