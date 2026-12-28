//! Streams tar and tar.gz entries through the shared extract state.

use super::limits::{ExtractState, SkipReason};
use super::path::safe_relative;
use super::{ArchiveError, ArchiveFormat};
use flate2::read::GzDecoder;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use tar::{Archive, EntryType};

pub(crate) fn extract_tar(
    archive: &Path,
    format: ArchiveFormat,
    state: &mut ExtractState<'_>,
) -> Result<(), ArchiveError> {
    let file = File::open(archive)
        .map_err(|source| ArchiveError::io(format!("open tar {}", archive.display()), source))?;
    match format {
        ArchiveFormat::TarGz => extract_tar_reader(GzDecoder::new(file), state),
        ArchiveFormat::Tar => extract_tar_reader(file, state),
        ArchiveFormat::Zip => Err(ArchiveError::UnknownFormat),
    }
}

fn extract_tar_reader<R: Read>(
    reader: R,
    state: &mut ExtractState<'_>,
) -> Result<(), ArchiveError> {
    let mut archive = Archive::new(reader);
    let entries = archive
        .entries()
        .map_err(|err| map_tar_error("read tar", &err))?;
    for entry in entries {
        let mut entry = entry.map_err(|err| map_tar_error("tar entry", &err))?;
        extract_tar_entry(&mut entry, state)?;
    }
    Ok(())
}

fn extract_tar_entry<R: Read>(
    entry: &mut tar::Entry<'_, R>,
    state: &mut ExtractState<'_>,
) -> Result<(), ArchiveError> {
    let path = entry
        .path()
        .map_err(|err| map_tar_error("tar path", &err))?
        .into_owned();
    let display = path.to_string_lossy().into_owned();
    let relative = safe_relative(&path)?;
    state.begin_entry()?;
    let kind = entry.header().entry_type();
    if kind.is_symlink() {
        return state.handle_link(&display, SkipReason::Symlink);
    }
    if kind.is_hard_link() {
        return state.handle_link(&display, SkipReason::HardLink);
    }
    if let Some(reason) = special_reason(kind) {
        state.skip(display, reason);
        return Ok(());
    }
    if kind.is_dir() {
        return state.add_dir(&relative);
    }
    write_tar_file(entry, &relative, &display, state)
}

fn write_tar_file<R: Read>(
    entry: &mut tar::Entry<'_, R>,
    relative: &Path,
    display: &str,
    state: &mut ExtractState<'_>,
) -> Result<(), ArchiveError> {
    let claimed = entry.size();
    let mode = entry.header().mode().unwrap_or(0);
    let before = state.bytes_written();
    state.write_file(relative, display, mode, entry)?;
    let written = state.bytes_written().saturating_sub(before);
    if written != claimed && state.wants(relative) {
        return Err(ArchiveError::corrupt(format!(
            "tar entry {display} size mismatch"
        )));
    }
    Ok(())
}

fn special_reason(kind: EntryType) -> Option<SkipReason> {
    if kind.is_character_special() || kind.is_block_special() {
        Some(SkipReason::Device)
    } else if kind.is_fifo() {
        Some(SkipReason::Fifo)
    } else if kind.is_file() || kind.is_dir() || kind.is_contiguous() || kind.is_gnu_sparse() {
        None
    } else {
        Some(SkipReason::Other)
    }
}

fn map_tar_error(context: &str, err: &std::io::Error) -> ArchiveError {
    ArchiveError::corrupt(format!("{context}: {err}"))
}
