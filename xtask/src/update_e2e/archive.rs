//! Release archives written by hand: valid ones for the feed and malformed ones that must be refused.

use super::{Result, fail, io_error};
use std::io::Write;

/// One archive member: a path (taken literally, `..` included) and its bytes.
pub(super) type Entry<'a> = (&'a str, &'a [u8]);

/// A `.zip` (Windows) or `.tar.gz` holding `entries` as executable regular files.
pub(super) fn build(entries: &[Entry<'_>], zip: bool) -> Result<Vec<u8>> {
    if zip {
        build_zip(entries)
    } else {
        build_tar_gz(entries)
    }
}

fn build_tar_gz(entries: &[Entry<'_>]) -> Result<Vec<u8>> {
    let mut tar = tar::Builder::new(Vec::new());
    for (path, bytes) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o755);
        header.set_entry_type(tar::EntryType::Regular);
        // `set_path` refuses `..`; the name field is written raw so the bad entry reaches the daemon.
        let name = &mut header.as_old_mut().name;
        if path.len() >= name.len() {
            return Err(fail(format!("archive path too long: {path}")));
        }
        name[..path.len()].copy_from_slice(path.as_bytes());
        header.set_cksum();
        tar.append(&header, *bytes).map_err(io_error)?;
    }
    let raw = tar.into_inner().map_err(io_error)?;
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(&raw).map_err(io_error)?;
    gz.finish().map_err(io_error)
}

fn build_zip(entries: &[Entry<'_>]) -> Result<Vec<u8>> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
    for (path, bytes) in entries {
        zip.start_file(*path, options)
            .map_err(|err| fail(format!("write the zip entry {path}: {err}")))?;
        zip.write_all(bytes).map_err(io_error)?;
    }
    let cursor = zip
        .finish()
        .map_err(|err| fail(format!("finish the zip: {err}")))?;
    Ok(cursor.into_inner())
}
