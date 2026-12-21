//! Filesystem [`AttachmentFiles`](kas_app::AttachmentFiles) under `<data>/projects/<id>/attachments/`.

use crate::RuntimeError;
use kas_app::{AppError, AppResult, AttachmentFiles, CopySummary, StoredFile, UnpackSummary};
use kas_domain::{AttachmentId, ProjectId};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Attachment files rooted at `{data_dir}/projects/<id>/attachments/`.
pub struct FsAttachmentFiles {
    projects_root: PathBuf,
}

impl FsAttachmentFiles {
    /// Builds an attachments root at `{data_dir}/projects`, creating the directory if needed.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when the directory cannot be created.
    pub fn new(data_dir: &Path) -> Result<Self, RuntimeError> {
        let projects_root = data_dir.join("projects");
        fs::create_dir_all(&projects_root).map_err(|source| {
            RuntimeError::io(
                format!("create attachments root {}", projects_root.display()),
                source,
            )
        })?;
        Ok(Self { projects_root })
    }

    fn attachments_dir(&self, project: ProjectId) -> PathBuf {
        self.projects_root
            .join(project.to_string())
            .join("attachments")
    }
}

#[async_trait::async_trait]
impl AttachmentFiles for FsAttachmentFiles {
    async fn store_bytes(
        &self,
        project: ProjectId,
        name: &str,
        bytes: &[u8],
    ) -> AppResult<StoredFile> {
        validate_file_name(name)?;
        let dir = self.attachments_dir(project);
        let name = name.to_owned();
        let bytes = bytes.to_vec();
        tokio::task::spawn_blocking(move || store_bytes_blocking(&dir, &name, &bytes))
            .await
            .map_err(|err| AppError::Runtime(format!("store attachment join: {err}")))?
    }

    async fn store_copy(&self, project: ProjectId, source: &Path) -> AppResult<StoredFile> {
        let dir = self.attachments_dir(project);
        let source = source.to_path_buf();
        tokio::task::spawn_blocking(move || store_copy_blocking(&dir, &source))
            .await
            .map_err(|err| AppError::Runtime(format!("copy attachment join: {err}")))?
    }

    async fn read(&self, project: ProjectId, sha256: &str, name: &str) -> AppResult<Vec<u8>> {
        validate_file_name(name)?;
        validate_sha256(sha256)?;
        let path = self.path(project, sha256, name);
        tokio::fs::read(&path)
            .await
            .map_err(|err| map_read_error(project, sha256, name, &path, &err))
    }

    fn path(&self, project: ProjectId, sha256: &str, name: &str) -> PathBuf {
        self.attachments_dir(project).join(sha256).join(name)
    }

    fn unpack_dir(&self, project: ProjectId, attachment: AttachmentId) -> PathBuf {
        self.attachments_dir(project)
            .join("unpacked")
            .join(attachment.to_string())
    }

    fn is_unpacked(&self, project: ProjectId, attachment: AttachmentId) -> bool {
        self.unpack_dir(project, attachment).is_dir()
    }

    async fn unpack(
        &self,
        project: ProjectId,
        sha256: &str,
        name: &str,
        attachment: AttachmentId,
    ) -> AppResult<UnpackSummary> {
        validate_file_name(name)?;
        validate_sha256(sha256)?;
        let archive = self.path(project, sha256, name);
        let dest = self.unpack_dir(project, attachment);
        tokio::task::spawn_blocking(move || {
            crate::attachment_unpack::unpack_blocking(&archive, &dest)
        })
        .await
        .map_err(|err| AppError::Runtime(format!("unpack attachment join: {err}")))?
    }

    async fn copy_unpacked(
        &self,
        project: ProjectId,
        attachment: AttachmentId,
        repo_root: &Path,
        target: &Path,
        overwrite: bool,
    ) -> AppResult<CopySummary> {
        let source = self.unpack_dir(project, attachment);
        let repo_root = repo_root.to_path_buf();
        let target = target.to_path_buf();
        tokio::task::spawn_blocking(move || {
            crate::attachment_copy::copy_unpacked_blocking(&source, &repo_root, &target, overwrite)
        })
        .await
        .map_err(|err| AppError::Runtime(format!("copy attachment join: {err}")))?
    }

    fn target_exists(&self, repo_root: &Path, target: &Path) -> bool {
        crate::attachment_copy::dest_exists_under(repo_root, target)
    }
}

fn store_bytes_blocking(dir: &Path, name: &str, bytes: &[u8]) -> AppResult<StoredFile> {
    fs::create_dir_all(dir)
        .map_err(|err| AppError::Runtime(format!("create attachments {}: {err}", dir.display())))?;
    let sha256 = hex_sha256(bytes);
    let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    commit_temp(dir, name, &sha256, |temp| {
        fs::write(temp, bytes)
            .map_err(|err| AppError::Runtime(format!("write temp attachment: {err}")))
    })?;
    Ok(StoredFile { sha256, size })
}

fn store_copy_blocking(dir: &Path, source: &Path) -> AppResult<StoredFile> {
    let name = regular_file_name(source)?;
    validate_file_name(&name)?;
    fs::create_dir_all(dir)
        .map_err(|err| AppError::Runtime(format!("create attachments {}: {err}", dir.display())))?;
    let temp = temp_path(dir);
    match copy_and_hash(source, &temp) {
        Ok(hashed) => {
            finish_rename(dir, &name, &hashed.sha256, &temp)?;
            Ok(hashed)
        }
        Err(err) => {
            let _ = fs::remove_file(&temp);
            Err(err)
        }
    }
}

fn copy_and_hash(source: &Path, temp: &Path) -> AppResult<StoredFile> {
    let mut output = File::create(temp)
        .map_err(|err| AppError::Runtime(format!("create temp attachment: {err}")))?;
    let mut hasher = Sha256::new();
    let size = crate::attachment_copy::for_each_chunk(source, |chunk| {
        hasher.update(chunk);
        output
            .write_all(chunk)
            .map_err(|err| AppError::Runtime(format!("write temp attachment: {err}")))
    })
    .map_err(|err| remap_copy_read(source, err))?;
    output
        .sync_all()
        .map_err(|err| AppError::Runtime(format!("sync temp attachment: {err}")))?;
    Ok(StoredFile {
        sha256: hex::encode(hasher.finalize()),
        size,
    })
}

fn remap_copy_read(source: &Path, err: AppError) -> AppError {
    match err {
        AppError::Runtime(message) if message.starts_with("read copy source:") => {
            map_source_error(source, &std::io::Error::other(message))
        }
        other => other,
    }
}

fn commit_temp(
    dir: &Path,
    name: &str,
    sha256: &str,
    write: impl FnOnce(&Path) -> AppResult<()>,
) -> AppResult<()> {
    let dest = dir.join(sha256).join(name);
    if dest.is_file() {
        return Ok(());
    }
    let temp = temp_path(dir);
    if let Err(err) = write(&temp) {
        let _ = fs::remove_file(&temp);
        return Err(err);
    }
    finish_rename(dir, name, sha256, &temp)
}

fn finish_rename(dir: &Path, name: &str, sha256: &str, temp: &Path) -> AppResult<()> {
    let dest_dir = dir.join(sha256);
    fs::create_dir_all(&dest_dir).map_err(|err| {
        let _ = fs::remove_file(temp);
        AppError::Runtime(format!("create hash dir {}: {err}", dest_dir.display()))
    })?;
    let dest = dest_dir.join(name);
    if dest.is_file() {
        let _ = fs::remove_file(temp);
        return Ok(());
    }
    if let Err(err) = fs::rename(temp, &dest) {
        let _ = fs::remove_file(temp);
        return Err(AppError::Runtime(format!(
            "rename attachment {}: {err}",
            dest.display()
        )));
    }
    Ok(())
}

fn temp_path(dir: &Path) -> PathBuf {
    crate::attachment_copy::store_temp_path(dir)
}

fn hex_sha256(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn validate_file_name(file: &str) -> AppResult<()> {
    crate::attachment_copy::validate_file_name(file)
}

fn validate_sha256(sha256: &str) -> AppResult<()> {
    crate::attachment_copy::validate_sha256(sha256)
}

fn regular_file_name(source: &Path) -> AppResult<String> {
    let meta = fs::metadata(source).map_err(|err| map_source_error(source, &err))?;
    if meta.is_dir() {
        return Err(AppError::Validation("path is a directory".into()));
    }
    source
        .file_name()
        .and_then(|value| value.to_str())
        .map(ToOwned::to_owned)
        .ok_or_else(|| AppError::Validation("file name is missing".into()))
}

fn map_read_error(
    project: ProjectId,
    sha256: &str,
    name: &str,
    path: &Path,
    err: &std::io::Error,
) -> AppError {
    match err.kind() {
        std::io::ErrorKind::NotFound => AppError::NotFound {
            entity: "attachment_file",
            id: format!("{project}/{sha256}/{name}"),
        },
        _ => AppError::Runtime(format!("read attachment {}: {err}", path.display())),
    }
}

fn map_source_error(source: &Path, err: &std::io::Error) -> AppError {
    match err.kind() {
        std::io::ErrorKind::NotFound => AppError::NotFound {
            entity: "file",
            id: source.display().to_string(),
        },
        _ => AppError::Runtime(format!(
            "read attachment source {}: {err}",
            source.display()
        )),
    }
}
