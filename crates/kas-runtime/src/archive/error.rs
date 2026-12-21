//! Errors returned by archive detection and extraction.

use std::io;
use std::path::PathBuf;
use thiserror::Error;

/// Failure while detecting or unpacking an archive.
#[derive(Debug, Error)]
pub enum ArchiveError {
    /// Entry path is absolute, empty, or contains `..`, a root, or a drive prefix.
    #[error("entry path leaves the folder: {path}")]
    PathEscape {
        /// Offending entry name as stored in the archive.
        path: String,
    },
    /// A symlink or hard link was present and [`super::LinkPolicy::Refuse`] is set.
    #[error("archive link refused: {path}")]
    LinkRefused {
        /// Entry name of the refused link.
        path: String,
    },
    /// One entry wrote more bytes than `max_entry_bytes`.
    #[error("archive entry {path} over {}", format_byte_limit(*.limit))]
    EntryTooLarge {
        /// Entry name.
        path: String,
        /// Configured per-entry byte limit.
        limit: u64,
    },
    /// Unpacked bytes exceeded `max_total_bytes`.
    #[error("unpacked size over {}", format_byte_limit(*.limit))]
    TooLarge {
        /// Configured total byte limit.
        limit: u64,
    },
    /// The archive contains more entries than `max_entries`.
    #[error("more than {limit} entries")]
    TooManyEntries {
        /// Configured entry-count limit.
        limit: u32,
    },
    /// Unpacked size divided by the archive file size exceeded `max_ratio`.
    #[error("compression ratio over {limit}")]
    RatioExceeded {
        /// Configured maximum ratio of written bytes to archive file size.
        limit: u32,
    },
    /// `dest` already exists; unpacking never overwrites it.
    #[error("unpack folder {} already exists", path.display())]
    DestinationExists {
        /// Path that was already present.
        path: PathBuf,
    },
    /// Magic bytes and the file extension did not identify a supported format.
    #[error("unknown archive format")]
    UnknownFormat,
    /// The archive is truncated, inconsistent, or contains an encrypted zip entry.
    #[error("corrupt archive: {0}")]
    Corrupt(String),
    /// Filesystem or stream I/O failed.
    #[error("{context}: {source}")]
    Io {
        /// What was being attempted.
        context: String,
        /// Underlying I/O error.
        #[source]
        source: io::Error,
    },
}

impl ArchiveError {
    /// Wraps an I/O error with a short context string.
    #[must_use]
    pub(crate) fn io(context: impl Into<String>, source: io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }

    /// Builds a corruption error.
    #[must_use]
    pub(crate) fn corrupt(message: impl Into<String>) -> Self {
        Self::Corrupt(message.into())
    }
}

fn format_byte_limit(limit: u64) -> String {
    const GIB: u64 = 1024 * 1024 * 1024;
    const MIB: u64 = 1024 * 1024;
    if limit >= GIB && limit.is_multiple_of(GIB) {
        format!("{} GiB", limit / GIB)
    } else if limit >= MIB && limit.is_multiple_of(MIB) {
        format!("{} MiB", limit / MIB)
    } else {
        format!("{limit} bytes")
    }
}
