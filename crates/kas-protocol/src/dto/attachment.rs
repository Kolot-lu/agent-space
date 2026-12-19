//! Chat attachment DTOs on the wire.

use crate::ids::{AttachmentId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How a stored attachment should be shown and previewed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentKind {
    /// Raster image (`image/png`, `image/jpeg`, `image/gif`, `image/webp`).
    Image,
    /// Text the agent can read (`text/*` and selected structured types).
    Text,
    /// Any other media type.
    Other,
}

/// Metadata for one stored chat attachment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AttachmentDto {
    /// Attachment id.
    pub id: AttachmentId,
    /// File name (no path separators).
    pub name: String,
    /// Media type.
    pub mime: String,
    /// `"image"`, `"text"` or `"other"`.
    pub kind: AttachmentKind,
    /// Size in bytes.
    pub size: u64,
    /// Creation time as Unix milliseconds.
    pub created_at: UnixMillis,
}
