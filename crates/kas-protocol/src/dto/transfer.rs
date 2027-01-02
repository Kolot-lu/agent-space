//! Chunked file transfer DTOs on the wire.

use crate::dto::AttachmentDto;
use crate::ids::{AttachmentId, DownloadId, ProjectId, UploadId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where an upload stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UploadDto {
    /// Upload id to use for the chunks.
    pub upload: UploadId,
    /// Bytes the daemon already holds; the next chunk starts here.
    pub received: u64,
    /// Largest raw chunk the daemon accepts, in bytes.
    pub chunk_bytes: u32,
    /// Set when the project already holds this content, so nothing needs sending.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attachment: Option<AttachmentDto>,
}

/// What a client wants to download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DownloadSource {
    /// A stored chat attachment.
    Attachment {
        /// Attachment to fetch.
        id: AttachmentId,
    },
    /// A file or folder under a project's root; folders come back as a zip.
    ProjectPath {
        /// Project whose root the path is relative to.
        project: ProjectId,
        /// Path relative to the project root.
        path: String,
    },
    /// A staged file of a move on its source.
    MoveFile {
        /// The move.
        id: crate::ids::MoveId,
        /// File name from the move's [`MoveFileDto`](crate::MoveFileDto).
        name: String,
    },
}

/// A prepared download.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DownloadDto {
    /// Download id for the chunk calls.
    pub download: DownloadId,
    /// File name to save as (`<folder>.zip` for a folder).
    pub name: String,
    /// Total size in bytes.
    pub size: u64,
    /// Lowercase hex SHA-256 of the whole content; the client verifies it after the last chunk.
    pub sha256: String,
}
