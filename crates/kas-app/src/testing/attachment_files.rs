//! In-memory [`AttachmentFiles`](crate::ports::AttachmentFiles) fake.

use crate::ports::{AttachmentFiles, StoredFile};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::ProjectId;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

type FileKey = (ProjectId, String, String);

/// In-memory attachment file store for service tests.
#[derive(Default)]
pub struct FakeAttachmentFiles {
    files: Mutex<HashMap<FileKey, Vec<u8>>>,
}

impl FakeAttachmentFiles {
    /// Empty file store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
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
        let sha256 = format!("{:x}", Sha256::digest(bytes));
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
