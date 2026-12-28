//! Unpack limits, skip records and the shared counting writer.

use super::ArchiveError;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

const DEFAULT_MAX_TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const DEFAULT_MAX_ENTRY_BYTES: u64 = 1024 * 1024 * 1024;
const DEFAULT_MAX_ENTRIES: u32 = 50_000;
const DEFAULT_MAX_RATIO: u32 = 200;
const COPY_BUF: usize = 8 * 1024;

/// How symlink and hard-link entries are handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinkPolicy {
    /// Any symlink or hard link fails the unpack.
    Refuse,
    /// Links are omitted and recorded; nothing is written for them.
    #[default]
    Skip,
}

/// Caps applied while streaming an archive into a destination directory.
#[derive(Debug, Clone)]
pub struct UnpackOptions {
    max_total_bytes: u64,
    max_entry_bytes: u64,
    max_entries: u32,
    max_ratio: u32,
    links: LinkPolicy,
    only_file: Option<String>,
}

impl Default for UnpackOptions {
    fn default() -> Self {
        Self {
            max_total_bytes: DEFAULT_MAX_TOTAL_BYTES,
            max_entry_bytes: DEFAULT_MAX_ENTRY_BYTES,
            max_entries: DEFAULT_MAX_ENTRIES,
            max_ratio: DEFAULT_MAX_RATIO,
            links: LinkPolicy::Skip,
            only_file: None,
        }
    }
}

impl UnpackOptions {
    /// Sets the maximum number of bytes written across all entries.
    #[must_use]
    pub fn max_total_bytes(mut self, max_total_bytes: u64) -> Self {
        self.max_total_bytes = max_total_bytes;
        self
    }

    /// Sets the maximum number of bytes written for a single entry.
    #[must_use]
    pub fn max_entry_bytes(mut self, max_entry_bytes: u64) -> Self {
        self.max_entry_bytes = max_entry_bytes;
        self
    }

    /// Sets the maximum number of entries (files, directories and skipped items).
    #[must_use]
    pub fn max_entries(mut self, max_entries: u32) -> Self {
        self.max_entries = max_entries;
        self
    }

    /// Sets the maximum ratio of written bytes to the archive file size.
    #[must_use]
    pub fn max_ratio(mut self, max_ratio: u32) -> Self {
        self.max_ratio = max_ratio;
        self
    }

    /// Sets whether links are skipped or refused.
    #[must_use]
    pub fn links(mut self, links: LinkPolicy) -> Self {
        self.links = links;
        self
    }

    /// Writes only the files called `name`, straight into the destination. Everything
    /// else is read past and never reaches the disk.
    #[must_use]
    pub fn only_file(mut self, name: impl Into<String>) -> Self {
        self.only_file = Some(name.into());
        self
    }

    pub(crate) fn link_policy(&self) -> LinkPolicy {
        self.links
    }

    pub(crate) fn entry_limit(&self) -> u32 {
        self.max_entries
    }
}

/// Why an archive entry was not extracted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    /// Symbolic link.
    Symlink,
    /// Hard link.
    HardLink,
    /// Character or block device.
    Device,
    /// FIFO / named pipe.
    Fifo,
    /// Any other special entry (socket, archive metadata, …).
    Other,
}

/// One archive entry that was not written to disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedEntry {
    /// Entry path as a UTF-8 string.
    pub path: String,
    /// Why the entry was skipped.
    pub reason: SkipReason,
}

/// Counts of what unpacking wrote or skipped.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UnpackReport {
    /// Regular files written.
    pub files: u32,
    /// Directories created from archive directory entries.
    pub dirs: u32,
    /// Bytes written for regular files.
    pub bytes: u64,
    /// Entries that were omitted.
    pub skipped: Vec<SkippedEntry>,
}

/// Mutable extraction state shared by the zip and tar readers.
pub(crate) struct ExtractState<'a> {
    dest_root: &'a Path,
    options: &'a UnpackOptions,
    archive_size: u64,
    entries: u32,
    report: UnpackReport,
}

impl<'a> ExtractState<'a> {
    pub(crate) fn new(dest_root: &'a Path, options: &'a UnpackOptions, archive_size: u64) -> Self {
        Self {
            dest_root,
            options,
            archive_size,
            entries: 0,
            report: UnpackReport::default(),
        }
    }

    pub(crate) fn finish(self) -> UnpackReport {
        self.report
    }

    pub(crate) fn begin_entry(&mut self) -> Result<(), ArchiveError> {
        let limit = self.options.entry_limit();
        if self.entries >= limit {
            return Err(ArchiveError::TooManyEntries { limit });
        }
        self.entries += 1;
        Ok(())
    }

    pub(crate) fn skip(&mut self, path: String, reason: SkipReason) {
        self.report.skipped.push(SkippedEntry { path, reason });
    }

    pub(crate) fn add_dir(&mut self, relative: &Path) -> Result<(), ArchiveError> {
        if self.options.only_file.is_some() {
            return Ok(());
        }
        let target = self.dest_root.join(relative);
        fs::create_dir_all(&target).map_err(|source| {
            ArchiveError::io(format!("create dir {}", target.display()), source)
        })?;
        self.report.dirs += 1;
        Ok(())
    }

    pub(crate) fn write_file(
        &mut self,
        relative: &Path,
        display: &str,
        mode: u32,
        reader: &mut dyn Read,
    ) -> Result<(), ArchiveError> {
        if !self.wants(relative) {
            return Ok(());
        }
        let target = match &self.options.only_file {
            Some(only) => self.dest_root.join(only),
            None => self.dest_root.join(relative),
        };
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|source| {
                ArchiveError::io(format!("create parent {}", parent.display()), source)
            })?;
        }
        let mut out = File::create(&target)
            .map_err(|source| ArchiveError::io(format!("create {}", target.display()), source))?;
        let written = self.copy_limited(display, reader, &mut out)?;
        drop(out);
        #[cfg(unix)]
        apply_exec_bit(&target, mode)?;
        #[cfg(not(unix))]
        let _ = mode;
        self.report.files += 1;
        self.report.bytes += written;
        Ok(())
    }

    /// Whether [`Self::write_file`] writes `relative` to disk.
    pub(crate) fn wants(&self, relative: &Path) -> bool {
        self.options
            .only_file
            .as_deref()
            .is_none_or(|only| relative.file_name().is_some_and(|name| name == only))
    }

    pub(crate) fn bytes_written(&self) -> u64 {
        self.report.bytes
    }

    fn copy_limited(
        &mut self,
        display: &str,
        reader: &mut dyn Read,
        writer: &mut File,
    ) -> Result<u64, ArchiveError> {
        let mut buf = [0_u8; COPY_BUF];
        let mut entry_bytes = 0_u64;
        loop {
            let read = reader
                .read(&mut buf)
                .map_err(|source| ArchiveError::io(format!("read entry {display}"), source))?;
            if read == 0 {
                break;
            }
            let chunk = u64::try_from(read).unwrap_or(u64::MAX);
            entry_bytes = entry_bytes.saturating_add(chunk);
            self.check_entry_bytes(display, entry_bytes)?;
            let total = self.report.bytes.saturating_add(entry_bytes);
            self.check_total_and_ratio(total)?;
            writer
                .write_all(&buf[..read])
                .map_err(|source| ArchiveError::io(format!("write entry {display}"), source))?;
        }
        Ok(entry_bytes)
    }

    fn check_entry_bytes(&self, display: &str, entry_bytes: u64) -> Result<(), ArchiveError> {
        if entry_bytes > self.options.max_entry_bytes {
            return Err(ArchiveError::EntryTooLarge {
                path: display.to_owned(),
                limit: self.options.max_entry_bytes,
            });
        }
        Ok(())
    }

    fn check_total_and_ratio(&self, total: u64) -> Result<(), ArchiveError> {
        if total > self.options.max_total_bytes {
            return Err(ArchiveError::TooLarge {
                limit: self.options.max_total_bytes,
            });
        }
        if ratio_exceeded(total, self.archive_size, self.options.max_ratio) {
            return Err(ArchiveError::RatioExceeded {
                limit: self.options.max_ratio,
            });
        }
        Ok(())
    }

    pub(crate) fn handle_link(
        &mut self,
        display: &str,
        reason: SkipReason,
    ) -> Result<(), ArchiveError> {
        match self.options.link_policy() {
            LinkPolicy::Refuse => Err(ArchiveError::LinkRefused {
                path: display.to_owned(),
            }),
            LinkPolicy::Skip => {
                self.skip(display.to_owned(), reason);
                Ok(())
            }
        }
    }
}

fn ratio_exceeded(total: u64, archive_size: u64, max_ratio: u32) -> bool {
    if archive_size == 0 {
        return total > 0;
    }
    total > u64::from(max_ratio).saturating_mul(archive_size)
}

#[cfg(unix)]
fn apply_exec_bit(target: &Path, mode: u32) -> Result<(), ArchiveError> {
    use std::os::unix::fs::PermissionsExt;
    if mode & 0o111 == 0 {
        return Ok(());
    }
    let mut perms = fs::metadata(target)
        .map(|meta| meta.permissions())
        .map_err(|source| ArchiveError::io(format!("stat {}", target.display()), source))?;
    perms.set_mode(0o755);
    fs::set_permissions(target, perms)
        .map_err(|source| ArchiveError::io(format!("chmod {}", target.display()), source))
}
