//! Upload half of [`TransferService`]: begin, chunk, finish, cancel.

use super::service::{CHUNK_BYTES, TransferService, check_size, not_found};
use crate::ports::{StoredFile, UploadRecord};
use crate::services::attachment::guess_mime;
use crate::services::lookup::load_project;
use crate::{AppError, AppResult};
use kas_domain::{Attachment, AttachmentId, ProjectId, UploadId};

/// Where an upload stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadState {
    /// Upload id to use for the chunks.
    pub upload: UploadId,
    /// Bytes already stored; the next chunk starts here.
    pub received: u64,
    /// Largest chunk the daemon accepts.
    pub chunk_bytes: u32,
    /// Set when the project already holds this content; nothing is left to send.
    pub attachment: Option<Attachment>,
}

impl TransferService {
    /// Starts an upload, resumes an unfinished one, or reports a duplicate.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown project; [`AppError::Validation`] for a bad name,
    /// hash, empty file or a size over the limit; storage and runtime failures.
    pub async fn begin_upload(
        &self,
        project: ProjectId,
        name: String,
        mime: Option<String>,
        size: u64,
        sha256: String,
    ) -> AppResult<UploadState> {
        load_project(&self.deps, project).await?;
        check_size(size)?;
        let mime = mime.unwrap_or_else(|| guess_mime(&name));
        let now = self.deps.clock.now();
        let id = UploadId::from_uuid(self.deps.ids.next_uuid());
        // The domain record validates the name and the hash exactly as `add_bytes` does.
        let probe = Attachment::new(
            AttachmentId::from_uuid(id.as_uuid()),
            project,
            name.clone(),
            mime.clone(),
            size,
            sha256.clone(),
            now,
        )?;
        if let Some(existing) = self.deps.attachments.find_by_hash(project, &sha256).await? {
            return Ok(done(id, size, existing));
        }
        if let Some(open) = self.uploads.find_open(project, &sha256, size).await? {
            return self.resume(open).await;
        }
        let record = UploadRecord {
            id,
            project,
            name: probe.name().to_owned(),
            mime,
            size,
            sha256,
            received: 0,
            updated_at: now,
        };
        self.uploads.save(&record).await?;
        Ok(state(id, 0))
    }

    /// Appends one chunk at `offset`.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown upload; [`AppError::Conflict`] with
    /// `expected offset N` when `offset` is not the stored byte count;
    /// [`AppError::Validation`] for an empty or oversized chunk or bytes past the declared size.
    pub async fn upload_chunk(
        &self,
        upload: UploadId,
        offset: u64,
        data: Vec<u8>,
    ) -> AppResult<UploadState> {
        let guard = self.upload_lock(upload);
        let _held = guard.lock().await;
        let record = self.load(upload).await?;
        if offset != record.received {
            return Err(AppError::Conflict(format!(
                "expected offset {}",
                record.received
            )));
        }
        let len = u64::try_from(data.len()).unwrap_or(u64::MAX);
        if len == 0 || len > u64::from(CHUNK_BYTES) {
            return Err(AppError::Validation(format!(
                "A chunk must carry 1 to {CHUNK_BYTES} bytes."
            )));
        }
        if offset.saturating_add(len) > record.size {
            return Err(AppError::Validation(
                "Chunk goes past the declared file size.".into(),
            ));
        }
        self.files
            .append_part(record.project, &upload.to_string(), offset, &data)
            .await?;
        let received = offset + len;
        self.uploads
            .set_received(upload, received, self.deps.clock.now())
            .await?;
        Ok(state(upload, received))
    }

    /// Checks the whole part and moves it into the project's attachment store.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown upload; [`AppError::Validation`] when bytes are
    /// missing or the hash differs (the part is then deleted); storage and runtime failures.
    pub async fn finish_upload(&self, upload: UploadId) -> AppResult<Attachment> {
        let guard = self.upload_lock(upload);
        let held = guard.lock().await;
        let record = self.load(upload).await?;
        if record.received != record.size {
            return Err(AppError::Validation(format!(
                "Upload is incomplete ({} of {} bytes)",
                record.received, record.size
            )));
        }
        let part = upload.to_string();
        let part_path = self.files.part_path(record.project, &part);
        let stored = match self.files.hash_file(&part_path).await {
            Ok(stored) => stored,
            // A retry after the rename already happened: the attachment is the answer.
            Err(AppError::NotFound { .. }) => return self.already_stored(&record).await,
            Err(err) => return Err(err),
        };
        if stored.sha256 != record.sha256 || stored.size != record.size {
            self.drop_upload(&record).await?;
            return Err(AppError::Validation(
                "Upload is corrupt (hash mismatch)".into(),
            ));
        }
        let dest = self
            .deps
            .attachment_files
            .path(record.project, &record.sha256, &record.name);
        self.files.commit_part(record.project, &part, &dest).await?;
        let attachment = self.record(&record, stored).await?;
        self.uploads.delete(upload).await?;
        drop(held);
        self.forget_lock(upload);
        tracing::info!(
            direction = "upload",
            project = %record.project,
            name = %attachment.name(),
            size = attachment.size(),
            sha256 = %attachment.sha256(),
            "transfer finished"
        );
        Ok(attachment)
    }

    /// Throws an upload away: part file and row.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown upload; runtime failures.
    pub async fn cancel_upload(&self, upload: UploadId) -> AppResult<()> {
        let guard = self.upload_lock(upload);
        let _held = guard.lock().await;
        let record = self.load(upload).await?;
        self.drop_upload(&record).await?;
        self.forget_lock(upload);
        Ok(())
    }

    pub(super) async fn drop_upload(&self, record: &UploadRecord) -> AppResult<()> {
        self.files
            .delete_part(record.project, &record.id.to_string())
            .await?;
        self.uploads.delete(record.id).await
    }

    async fn load(&self, id: UploadId) -> AppResult<UploadRecord> {
        self.uploads
            .get(id)
            .await?
            .ok_or_else(|| not_found("upload", &id))
    }

    /// Re-reads how many bytes really are on disk: a lost part restarts from what is there.
    async fn resume(&self, mut open: UploadRecord) -> AppResult<UploadState> {
        let on_disk = self
            .files
            .part_len(open.project, &open.id.to_string())
            .await?;
        open.received = open.received.min(on_disk);
        open.updated_at = self.deps.clock.now();
        self.uploads
            .set_received(open.id, open.received, open.updated_at)
            .await?;
        Ok(state(open.id, open.received))
    }

    async fn already_stored(&self, record: &UploadRecord) -> AppResult<Attachment> {
        let found = self
            .deps
            .attachments
            .find_by_hash(record.project, &record.sha256)
            .await?;
        let Some(attachment) = found else {
            return Err(not_found("upload part", &record.id));
        };
        self.uploads.delete(record.id).await?;
        Ok(attachment)
    }

    async fn record(&self, record: &UploadRecord, stored: StoredFile) -> AppResult<Attachment> {
        self.attachments
            .record_or_existing(
                record.project,
                record.name.clone(),
                record.mime.clone(),
                stored,
            )
            .await
    }
}

fn state(upload: UploadId, received: u64) -> UploadState {
    UploadState {
        upload,
        received,
        chunk_bytes: CHUNK_BYTES,
        attachment: None,
    }
}

fn done(upload: UploadId, size: u64, attachment: Attachment) -> UploadState {
    UploadState {
        received: size,
        attachment: Some(attachment),
        ..state(upload, size)
    }
}
