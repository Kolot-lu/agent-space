//! Idempotent unpack of a stored archive attachment.

use super::service::AttachmentService;
use crate::ports::UnpackSummary;
use crate::{AppResult, ProjectScope};
use kas_domain::{Attachment, AttachmentId};
use std::path::PathBuf;

/// Result of unpacking one attachment, or of finding it already unpacked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnpackedAttachment {
    /// Attachment metadata.
    pub attachment: Attachment,
    /// Directory that holds (or will hold) the unpacked tree.
    pub dir: PathBuf,
    /// Unpack counts; [`None`] when the directory already existed.
    pub summary: Option<UnpackSummary>,
}

impl AttachmentService {
    /// Unpacks attachment `id` into its own folder, or returns the existing folder.
    ///
    /// # Errors
    /// [`crate::AppError::NotFound`] when missing or outside `scope`; validation
    /// failures when the file is not an archive or unpacking is refused; runtime
    /// failures from the file store.
    pub async fn unpack(
        &self,
        scope: ProjectScope,
        id: AttachmentId,
    ) -> AppResult<UnpackedAttachment> {
        let attachment = self.get(scope, id).await?;
        let files = &self.deps.attachment_files;
        let dir = files.unpack_dir(attachment.project(), attachment.id());
        if files.is_unpacked(attachment.project(), attachment.id()) {
            return Ok(UnpackedAttachment {
                attachment,
                dir,
                summary: None,
            });
        }
        let summary = files
            .unpack(
                attachment.project(),
                attachment.sha256(),
                attachment.name(),
                attachment.id(),
            )
            .await?;
        Ok(UnpackedAttachment {
            attachment,
            dir,
            summary: Some(summary),
        })
    }
}
