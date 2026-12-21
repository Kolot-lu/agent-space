//! In-memory [`AttachmentFiles`](crate::ports::AttachmentFiles) fake.

use crate::ports::{AttachmentFiles, CopySummary, StoredFile, UnpackSummary};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{AttachmentId, ProjectId};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

type FileKey = (ProjectId, String, String);

/// One recorded [`AttachmentFiles::unpack`] call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnpackCall {
    /// Project that owns the attachment.
    pub project: ProjectId,
    /// Content hash of the stored file.
    pub sha256: String,
    /// Stored file name.
    pub name: String,
    /// Attachment id used as the unpack folder name.
    pub attachment: AttachmentId,
}

/// In-memory attachment file store for service tests.
#[derive(Default)]
pub struct FakeAttachmentFiles {
    files: Mutex<HashMap<FileKey, Vec<u8>>>,
    unpacked: Mutex<HashSet<(ProjectId, AttachmentId)>>,
    unpack_calls: Mutex<Vec<UnpackCall>>,
    unpack_result: Mutex<Option<AppResult<UnpackSummary>>>,
}

impl FakeAttachmentFiles {
    /// Empty file store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Overrides the next unpack results until cleared.
    pub fn set_unpack_result(&self, result: AppResult<UnpackSummary>) {
        *lock(&self.unpack_result) = Some(result);
    }

    /// Recorded unpack calls, oldest first.
    #[must_use]
    pub fn unpack_calls(&self) -> Vec<UnpackCall> {
        lock(&self.unpack_calls).clone()
    }
}

#[async_trait::async_trait]
impl AttachmentFiles for FakeAttachmentFiles {
    async fn store_bytes(
        &self,
        project: ProjectId,
        name: &str,
        bytes: &[u8],
    ) -> AppResult<StoredFile> {
        validate_store_name(name)?;
        let sha256 = hex::encode(Sha256::digest(bytes));
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        lock(&self.files).insert((project, sha256.clone(), name.to_owned()), bytes.to_vec());
        Ok(StoredFile { sha256, size })
    }

    async fn store_copy(&self, project: ProjectId, source: &Path) -> AppResult<StoredFile> {
        let (name, bytes) = read_regular_file(source)?;
        self.store_bytes(project, &name, &bytes).await
    }

    async fn read(&self, project: ProjectId, sha256: &str, name: &str) -> AppResult<Vec<u8>> {
        validate_store_name(name)?;
        lock(&self.files)
            .get(&(project, sha256.to_owned(), name.to_owned()))
            .cloned()
            .ok_or_else(|| AppError::NotFound {
                entity: "attachment_file",
                id: format!("{project}/{sha256}/{name}"),
            })
    }

    fn path(&self, project: ProjectId, sha256: &str, name: &str) -> PathBuf {
        PathBuf::from("projects")
            .join(project.to_string())
            .join("attachments")
            .join(sha256)
            .join(name)
    }

    fn unpack_dir(&self, project: ProjectId, attachment: AttachmentId) -> PathBuf {
        PathBuf::from("projects")
            .join(project.to_string())
            .join("attachments")
            .join("unpacked")
            .join(attachment.to_string())
    }

    fn is_unpacked(&self, project: ProjectId, attachment: AttachmentId) -> bool {
        lock(&self.unpacked).contains(&(project, attachment))
    }

    async fn unpack(
        &self,
        project: ProjectId,
        sha256: &str,
        name: &str,
        attachment: AttachmentId,
    ) -> AppResult<UnpackSummary> {
        lock(&self.unpack_calls).push(UnpackCall {
            project,
            sha256: sha256.to_owned(),
            name: name.to_owned(),
            attachment,
        });
        if let Some(result) = lock(&self.unpack_result).clone() {
            if result.is_ok() {
                lock(&self.unpacked).insert((project, attachment));
            }
            return result;
        }
        if !looks_like_archive(name) {
            return Err(AppError::Validation(
                "Not an archive (zip, tar or tar.gz)".into(),
            ));
        }
        lock(&self.unpacked).insert((project, attachment));
        Ok(UnpackSummary {
            files: 1,
            dirs: 0,
            bytes: 1,
            skipped: Vec::new(),
        })
    }

    async fn copy_unpacked(
        &self,
        project: ProjectId,
        attachment: AttachmentId,
        repo_root: &Path,
        target: &Path,
        overwrite: bool,
    ) -> AppResult<CopySummary> {
        if !self.is_unpacked(project, attachment) {
            return Err(AppError::Validation("Unpack the attachment first".into()));
        }
        if !overwrite && self.target_exists(repo_root, target) {
            return Err(AppError::Validation("Target folder already exists".into()));
        }
        let dest = repo_root.join(target);
        std::fs::create_dir_all(&dest).map_err(|err| {
            AppError::Runtime(format!("create copy dest {}: {err}", dest.display()))
        })?;
        let marker = dest.join("copied.txt");
        std::fs::write(&marker, b"copied").map_err(|err| {
            AppError::Runtime(format!("write copy dest {}: {err}", marker.display()))
        })?;
        Ok(CopySummary { files: 1, bytes: 6 })
    }

    fn target_exists(&self, repo_root: &Path, target: &Path) -> bool {
        repo_root.join(target).exists()
    }
}

fn looks_like_archive(name: &str) -> bool {
    let path = Path::new(name);
    if path.extension().is_some_and(|ext| {
        ext.eq_ignore_ascii_case("zip")
            || ext.eq_ignore_ascii_case("tar")
            || ext.eq_ignore_ascii_case("tgz")
    }) {
        return true;
    }
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("gz"))
        && path
            .file_stem()
            .and_then(|stem| Path::new(stem).extension())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("tar"))
}

fn read_regular_file(source: &Path) -> AppResult<(String, Vec<u8>)> {
    let meta = std::fs::metadata(source).map_err(|err| source_io_error(source, &err))?;
    if meta.is_dir() {
        return Err(AppError::Validation("path is a directory".into()));
    }
    let name = source
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| AppError::Validation("file name is missing".into()))?
        .to_owned();
    let bytes = std::fs::read(source).map_err(|err| source_io_error(source, &err))?;
    Ok((name, bytes))
}

fn source_io_error(source: &Path, err: &std::io::Error) -> AppError {
    if err.kind() == std::io::ErrorKind::NotFound {
        return AppError::NotFound {
            entity: "file",
            id: source.display().to_string(),
        };
    }
    AppError::Runtime(format!(
        "cannot use attachment source {}: {err}",
        source.display()
    ))
}

fn validate_store_name(name: &str) -> AppResult<()> {
    let bad = name.is_empty()
        || name == "."
        || name == ".."
        || name.bytes().any(|byte| matches!(byte, b'/' | b'\\' | 0));
    if bad {
        Err(AppError::Validation("invalid attachment file name".into()))
    } else {
        Ok(())
    }
}
