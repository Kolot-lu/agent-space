//! [`AttachmentService`]: store, look up and locate chat attachments.

use super::mime::guess_mime;
use crate::ports::StoredFile;
use crate::{AppError, AppResult, Deps};
use kas_domain::{Attachment, AttachmentId, AttachmentKind, ProjectId};
use std::path::{Path, PathBuf};

/// Maximum accepted attachment size (20 MiB).
pub const ATTACHMENT_MAX_BYTES: u64 = 20 * 1024 * 1024;

const MIB: u64 = 1024 * 1024;

/// Stores and retrieves files attached to agent chats.
pub struct AttachmentService {
    deps: Deps,
}

impl AttachmentService {
    /// Builds a service over the shared dependency bundle.
    #[must_use]
    pub fn new(deps: Deps) -> Self {
        Self { deps }
    }

    /// Stores `bytes` under `name` for `project`, deduping by content hash.
    ///
    /// # Errors
    /// [`AppError::Validation`] when the file is empty, too large, or the name is invalid;
    /// [`AppError::Domain`] on record validation; storage or runtime failures otherwise.
    pub async fn add_bytes(
        &self,
        project: ProjectId,
        name: String,
        mime: Option<String>,
        bytes: Vec<u8>,
    ) -> AppResult<Attachment> {
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        check_size(size)?;
        let mime = mime.unwrap_or_else(|| guess_mime(&name));
        let stored = self
            .deps
            .attachment_files
            .store_bytes(project, &name, &bytes)
            .await?;
        self.record_or_existing(project, name, mime, stored).await
    }

    /// Copies a local file into the project store, deduping by content hash.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when `path` is missing; [`AppError::Validation`] for
    /// directories, empty files, oversized files or a bad name; storage or runtime failures.
    pub async fn add_path(&self, project: ProjectId, path: PathBuf) -> AppResult<Attachment> {
        let meta = file_meta(&path).await?;
        check_size(meta.len())?;
        let name = file_name(&path)?;
        let mime = guess_mime(&name);
        let stored = self
            .deps
            .attachment_files
            .store_copy(project, &path)
            .await?;
        self.record_or_existing(project, name, mime, stored).await
    }

    /// Loads an attachment by id.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when missing, or storage failures.
    pub async fn get(&self, id: AttachmentId) -> AppResult<Attachment> {
        self.deps
            .attachments
            .get(id)
            .await?
            .ok_or_else(|| not_found_attachment(id))
    }

    /// Loads an attachment that belongs to `project`.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when missing or owned by another project.
    pub async fn get_in_project(
        &self,
        project: ProjectId,
        id: AttachmentId,
    ) -> AppResult<Attachment> {
        load_in_project(&self.deps, project, id).await
    }

    /// Loads image bytes for a preview.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when missing; [`AppError::Validation`] when the
    /// attachment is not an image; storage failures when the file cannot be read.
    pub async fn image_content(&self, id: AttachmentId) -> AppResult<(Attachment, Vec<u8>)> {
        let attachment = self.get(id).await?;
        if attachment.kind() != AttachmentKind::Image {
            return Err(AppError::Validation(
                "Preview is only available for images".into(),
            ));
        }
        let bytes = self
            .deps
            .attachment_files
            .read(attachment.project(), attachment.sha256(), attachment.name())
            .await?;
        Ok((attachment, bytes))
    }

    /// Newest `limit` attachments of `project`, newest first.
    ///
    /// # Errors
    /// Returns storage failures from the attachment repository.
    pub async fn list(&self, project: ProjectId, limit: usize) -> AppResult<Vec<Attachment>> {
        self.deps.attachments.list_by_project(project, limit).await
    }

    /// Path of the stored file for `att`.
    #[must_use]
    pub fn file_path(&self, att: &Attachment) -> PathBuf {
        self.deps
            .attachment_files
            .path(att.project(), att.sha256(), att.name())
    }

    async fn record_or_existing(
        &self,
        project: ProjectId,
        name: String,
        mime: String,
        stored: StoredFile,
    ) -> AppResult<Attachment> {
        if let Some(existing) = self
            .deps
            .attachments
            .find_by_hash(project, &stored.sha256)
            .await?
        {
            return Ok(existing);
        }
        let attachment = Attachment::new(
            AttachmentId::from_uuid(self.deps.ids.next_uuid()),
            project,
            name,
            mime,
            stored.size,
            stored.sha256,
            self.deps.clock.now(),
        )?;
        self.deps.attachments.save(&attachment).await?;
        Ok(attachment)
    }
}

/// Loads `id` and requires it to belong to `project`.
pub(crate) async fn load_in_project(
    deps: &Deps,
    project: ProjectId,
    id: AttachmentId,
) -> AppResult<Attachment> {
    let attachment = deps
        .attachments
        .get(id)
        .await?
        .ok_or_else(|| not_found_attachment(id))?;
    if attachment.project() != project {
        return Err(not_found_attachment(id));
    }
    Ok(attachment)
}

fn not_found_attachment(id: AttachmentId) -> AppError {
    AppError::NotFound {
        entity: "attachment",
        id: id.to_string(),
    }
}

fn check_size(size: u64) -> AppResult<()> {
    if size == 0 {
        return Err(AppError::Validation("File is empty.".into()));
    }
    if size > ATTACHMENT_MAX_BYTES {
        let mb = size.div_ceil(MIB);
        return Err(AppError::Validation(format!(
            "File is too large ({mb} MB). The limit is 20 MB."
        )));
    }
    Ok(())
}

async fn file_meta(path: &Path) -> AppResult<std::fs::Metadata> {
    let meta = tokio::fs::metadata(path).await.map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            AppError::NotFound {
                entity: "file",
                id: path.display().to_string(),
            }
        } else {
            AppError::Runtime(format!("stat {}: {err}", path.display()))
        }
    })?;
    if meta.is_dir() {
        return Err(AppError::Validation("path is a directory".into()));
    }
    Ok(meta)
}

fn file_name(path: &Path) -> AppResult<String> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(ToOwned::to_owned)
        .ok_or_else(|| AppError::Validation("file name is missing".into()))
}
