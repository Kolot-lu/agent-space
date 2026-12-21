//! Streams zip entries through the shared extract state.

use super::ArchiveError;
use super::limits::{ExtractState, SkipReason};
use super::path::safe_relative;
use std::fs::File;
use std::path::Path;
use zip::ZipArchive;

const S_IFMT: u32 = 0o170_000;
const S_IFLNK: u32 = 0o120_000;
const S_IFCHR: u32 = 0o020_000;
const S_IFBLK: u32 = 0o060_000;
const S_IFIFO: u32 = 0o010_000;
const S_IFSOCK: u32 = 0o140_000;

pub(crate) fn extract_zip(
    archive: &Path,
    state: &mut ExtractState<'_>,
) -> Result<(), ArchiveError> {
    let file = File::open(archive)
        .map_err(|source| ArchiveError::io(format!("open zip {}", archive.display()), source))?;
    let mut zip =
        ZipArchive::new(file).map_err(|err| ArchiveError::corrupt(format!("read zip: {err}")))?;
    for index in 0..zip.len() {
        extract_zip_entry(&mut zip, index, state)?;
    }
    Ok(())
}

fn extract_zip_entry(
    zip: &mut ZipArchive<File>,
    index: usize,
    state: &mut ExtractState<'_>,
) -> Result<(), ArchiveError> {
    let mut entry = zip
        .by_index(index)
        .map_err(|err| ArchiveError::corrupt(format!("zip entry: {err}")))?;
    let raw_name = entry
        .name()
        .map_err(|err| ArchiveError::corrupt(format!("zip entry name: {err}")))?
        .into_owned();
    if entry.encrypted() {
        return Err(ArchiveError::corrupt(format!("encrypted entry {raw_name}")));
    }
    let relative = safe_relative(Path::new(&raw_name))?;
    state.begin_entry()?;
    if let Some(reason) = zip_skip_reason(&entry) {
        return skip_or_refuse(state, &raw_name, reason);
    }
    if entry.is_dir() {
        return state.add_dir(&relative);
    }
    let mode = entry.unix_mode().unwrap_or(0);
    state.write_file(&relative, &raw_name, mode, &mut entry)
}

fn zip_skip_reason(entry: &zip::read::ZipFile<'_, File>) -> Option<SkipReason> {
    if entry.is_symlink() {
        return Some(SkipReason::Symlink);
    }
    let mode = entry.unix_mode()?;
    match mode & S_IFMT {
        S_IFLNK => Some(SkipReason::Symlink),
        S_IFCHR | S_IFBLK => Some(SkipReason::Device),
        S_IFIFO => Some(SkipReason::Fifo),
        S_IFSOCK => Some(SkipReason::Other),
        _ => None,
    }
}

fn skip_or_refuse(
    state: &mut ExtractState<'_>,
    raw_name: &str,
    reason: SkipReason,
) -> Result<(), ArchiveError> {
    match reason {
        SkipReason::Symlink | SkipReason::HardLink => state.handle_link(raw_name, reason),
        other => {
            state.skip(raw_name.to_owned(), other);
            Ok(())
        }
    }
}
