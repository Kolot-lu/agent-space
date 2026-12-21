//! Filesystem [`AttachmentFiles`](kas_app::AttachmentFiles) under `<data>/projects/<id>/attachments/`.

use crate::RuntimeError;
use kas_app::{AppError, AppResult, AttachmentFiles, StoredFile, UnpackSummary};
use kas_domain::{AttachmentId, ProjectId};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const COPY_BUF: usize = 8 * 1024;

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
    let mut input = File::open(source).map_err(|err| map_source_error(source, &err))?;
    let mut output = File::create(temp)
        .map_err(|err| AppError::Runtime(format!("create temp attachment: {err}")))?;
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; COPY_BUF];
    let mut size = 0_u64;
    loop {
        let n = input
            .read(&mut buf)
            .map_err(|err| AppError::Runtime(format!("read attachment source: {err}")))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        output
            .write_all(&buf[..n])
            .map_err(|err| AppError::Runtime(format!("write temp attachment: {err}")))?;
        size = size.saturating_add(u64::try_from(n).unwrap_or(0));
    }
    output
        .sync_all()
        .map_err(|err| AppError::Runtime(format!("sync temp attachment: {err}")))?;
    Ok(StoredFile {
        sha256: hex_digest(hasher.finalize().as_slice()),
        size,
    })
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
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    dir.join(format!(".tmp-{nanos}"))
}

fn hex_sha256(bytes: &[u8]) -> String {
    hex_digest(Sha256::digest(bytes).as_slice())
}

fn hex_digest(bytes: &[u8]) -> String {
    hex::encode(bytes)
}

fn validate_file_name(file: &str) -> AppResult<()> {
    if file.is_empty() {
        return Err(AppError::Validation("attachment file name is empty".into()));
    }
    let path = Path::new(file);
    if path
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
        || file.contains('/')
        || file.contains('\\')
        || file.contains('\0')
        || file == "."
        || file == ".."
    {
        return Err(AppError::Validation(
            "attachment file name must not contain path separators".into(),
        ));
    }
    Ok(())
}

fn validate_sha256(sha256: &str) -> AppResult<()> {
    let valid = sha256.len() == 64
        && sha256
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase());
    if valid {
        Ok(())
    } else {
        Err(AppError::Validation(
            "attachment hash must be 64 lowercase hex characters".into(),
        ))
    }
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
