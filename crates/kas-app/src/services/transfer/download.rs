//! Download half of [`TransferService`]: begin, chunk, finish.

use super::service::{CHUNK_BYTES, TransferService, UPLOAD_MAX_BYTES, not_found};
use crate::scope::ProjectScope;
use crate::services::attachment::load_attachment;
use crate::services::lock;
use crate::services::lookup::load_project;
use crate::{AppError, AppResult};
use kas_domain::{AttachmentId, DownloadId, ProjectId};
use std::path::PathBuf;
use time::OffsetDateTime;

/// What a client wants to fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadSource {
    /// A stored attachment.
    Attachment(AttachmentId),
    /// A file or folder under a project's root; folders come back zipped.
    ProjectPath {
        /// Project whose root the path is relative to.
        project: ProjectId,
        /// Path relative to the project root.
        path: String,
    },
}

/// What the client needs to read a download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadInfo {
    /// Download id for the chunk calls.
    pub download: DownloadId,
    /// File name to save as (`<folder>.zip` for a folder).
    pub name: String,
    /// Total size in bytes.
    pub size: u64,
    /// Lowercase hex SHA-256 of the whole content.
    pub sha256: String,
}

/// One chunk of a download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadChunk {
    /// Raw bytes, at most [`CHUNK_BYTES`].
    pub data: Vec<u8>,
    /// Whether this chunk reaches the end.
    pub eof: bool,
}

pub(super) struct DownloadEntry {
    project: ProjectId,
    path: PathBuf,
    size: u64,
    /// Name of the temporary zip part, when the source was a folder.
    zip: Option<String>,
    pub(super) touched: OffsetDateTime,
}

impl TransferService {
    /// Prepares a download; a folder is zipped first so size and hash are known.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for a missing attachment, project or path;
    /// [`AppError::Validation`] for a path outside the project or a folder over the limit.
    pub async fn begin_download(&self, source: DownloadSource) -> AppResult<DownloadInfo> {
        self.drop_stale_downloads().await;
        let download = DownloadId::from_uuid(self.deps.ids.next_uuid());
        let (info, entry) = match source {
            DownloadSource::Attachment(id) => self.prepare_attachment(download, id).await?,
            DownloadSource::ProjectPath { project, path } => {
                self.prepare_path(download, project, &path).await?
            }
        };
        lock(&self.downloads).insert(download, entry);
        Ok(info)
    }

    /// Reads the chunk of `download` that starts at `offset`.
    ///
    /// # Errors
    /// [`AppError::NotFound`] for an unknown download; [`AppError::Validation`] past the end.
    pub async fn download_chunk(
        &self,
        download: DownloadId,
        offset: u64,
    ) -> AppResult<DownloadChunk> {
        let (path, size) = {
            let mut map = lock(&self.downloads);
            let entry = map
                .get_mut(&download)
                .ok_or_else(|| not_found("download", &download))?;
            entry.touched = self.deps.clock.now();
            (entry.path.clone(), entry.size)
        };
        if offset > size {
            return Err(AppError::Validation("Offset is past the end.".into()));
        }
        let max = usize::try_from(CHUNK_BYTES).unwrap_or(usize::MAX);
        let data = self.files.read_range(&path, offset, max).await?;
        let end = offset.saturating_add(u64::try_from(data.len()).unwrap_or(u64::MAX));
        Ok(DownloadChunk {
            eof: end >= size,
            data,
        })
    }

    /// Ends a download and removes its temporary zip. An unknown id is fine (already done).
    ///
    /// # Errors
    /// Returns runtime failures from deleting the zip.
    pub async fn finish_download(&self, download: DownloadId) -> AppResult<()> {
        let entry = lock(&self.downloads).remove(&download);
        match entry {
            Some(entry) => self.release(entry).await,
            None => Ok(()),
        }
    }

    async fn prepare_attachment(
        &self,
        download: DownloadId,
        id: AttachmentId,
    ) -> AppResult<(DownloadInfo, DownloadEntry)> {
        let attachment = load_attachment(&self.deps, ProjectScope::Owner, id).await?;
        let path = self.attachments.file_path(&attachment);
        let info = DownloadInfo {
            download,
            name: attachment.name().to_owned(),
            size: attachment.size(),
            sha256: attachment.sha256().to_owned(),
        };
        let entry = self.entry(attachment.project(), path, info.size, None);
        log_begin(attachment.project(), &info);
        Ok((info, entry))
    }

    async fn prepare_path(
        &self,
        download: DownloadId,
        project: ProjectId,
        relative: &str,
    ) -> AppResult<(DownloadInfo, DownloadEntry)> {
        let root = load_project(&self.deps, project)
            .await?
            .root()
            .to_path_buf();
        let resolved = self.files.resolve_in_root(&root, relative).await?;
        let (path, name, zip) = if resolved.is_dir {
            let part = format!("{download}.zip");
            let summary = self
                .files
                .zip_dir(project, &part, &resolved.path, UPLOAD_MAX_BYTES)
                .await?;
            if summary.skipped_links > 0 {
                tracing::info!(skipped = summary.skipped_links, "symlinks left out of zip");
            }
            let name = format!("{}.zip", base_name(&resolved.path));
            (self.files.part_path(project, &part), name, Some(part))
        } else {
            let name = base_name(&resolved.path);
            (resolved.path, name, None)
        };
        let stored = match self.files.hash_file(&path).await {
            Ok(stored) => stored,
            Err(err) => {
                self.release_zip(project, zip.as_deref()).await;
                return Err(err);
            }
        };
        let info = DownloadInfo {
            download,
            name,
            size: stored.size,
            sha256: stored.sha256,
        };
        log_begin(project, &info);
        Ok((info.clone(), self.entry(project, path, info.size, zip)))
    }

    fn entry(
        &self,
        project: ProjectId,
        path: PathBuf,
        size: u64,
        zip: Option<String>,
    ) -> DownloadEntry {
        DownloadEntry {
            project,
            path,
            size,
            zip,
            touched: self.deps.clock.now(),
        }
    }

    /// Forgets downloads untouched for 24 h and deletes their zips.
    async fn drop_stale_downloads(&self) {
        let cutoff = self.deps.clock.now() - super::service::STALE_AFTER;
        let stale: Vec<DownloadEntry> = {
            let mut map = lock(&self.downloads);
            let ids: Vec<DownloadId> = map
                .iter()
                .filter(|(_, entry)| entry.touched < cutoff)
                .map(|(id, _)| *id)
                .collect();
            ids.iter().filter_map(|id| map.remove(id)).collect()
        };
        for entry in stale {
            if let Err(err) = self.release(entry).await {
                tracing::warn!(error = %err, "stale download cleanup failed");
            }
        }
    }

    async fn release(&self, entry: DownloadEntry) -> AppResult<()> {
        match entry.zip {
            Some(part) => self.files.delete_part(entry.project, &part).await,
            None => Ok(()),
        }
    }

    async fn release_zip(&self, project: ProjectId, zip: Option<&str>) {
        if let Some(part) = zip {
            let _ = self.files.delete_part(project, part).await;
        }
    }
}

fn log_begin(project: ProjectId, info: &DownloadInfo) {
    tracing::info!(
        direction = "download",
        project = %project,
        name = %info.name,
        size = info.size,
        sha256 = %info.sha256,
        "transfer prepared"
    );
}

fn base_name(path: &std::path::Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .map_or_else(|| "project".to_owned(), ToOwned::to_owned)
}
