//! Shared file-change mapping.

use kas_app::FileChange as AppFile;
use kas_protocol::FileChange;

/// Maps an application file change to the wire DTO.
#[must_use]
pub(crate) fn file_change(change: &AppFile) -> FileChange {
    FileChange {
        path: change.path.clone(),
        added: change.added,
        removed: change.removed,
        binary: change.binary,
    }
}

/// Maps a slice of file changes.
#[must_use]
pub(crate) fn file_changes(files: &[AppFile]) -> Vec<FileChange> {
    files.iter().map(file_change).collect()
}
