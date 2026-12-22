//! Filesystem [`TransferFiles`](kas_app::TransferFiles): part files under
//! `<data>/projects/<id>/attachments/partial/`.

use crate::RuntimeError;
use kas_app::{AppError, AppResult, ResolvedPath, StoredFile, TransferFiles, ZipSummary};
use kas_domain::ProjectId;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const HASH_BUF: usize = 64 * 1024;

/// Part files and ranged reads for chunked transfer.
pub struct FsTransferFiles {
    projects_root: PathBuf,
}

impl FsTransferFiles {
    /// Roots part files at `{data_dir}/projects`, creating the directory if needed.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when the directory cannot be created.
    pub fn new(data_dir: &Path) -> Result<Self, RuntimeError> {
        let projects_root = data_dir.join("projects");
        fs::create_dir_all(&projects_root).map_err(|source| {
            RuntimeError::io(
                format!("create transfer root {}", projects_root.display()),
                source,
            )
        })?;
        Ok(Self { projects_root })
    }

    fn part(&self, project: ProjectId, name: &str) -> AppResult<PathBuf> {
        crate::attachment_copy::validate_file_name(name)?;
        Ok(self.part_path(project, name))
    }
}

#[async_trait::async_trait]
impl TransferFiles for FsTransferFiles {
    fn part_path(&self, project: ProjectId, name: &str) -> PathBuf {
        self.projects_root
            .join(project.to_string())
            .join("attachments")
            .join("partial")
            .join(name)
    }

    async fn part_len(&self, project: ProjectId, name: &str) -> AppResult<u64> {
        let path = self.part(project, name)?;
        blocking(move || match fs::metadata(&path) {
            Ok(meta) => Ok(meta.len()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(0),
            Err(err) => Err(io("stat part", &path, &err)),
        })
        .await
    }

    async fn append_part(
        &self,
        project: ProjectId,
        name: &str,
        received: u64,
        data: &[u8],
    ) -> AppResult<()> {
        let path = self.part(project, name)?;
        let data = data.to_vec();
        blocking(move || append_blocking(&path, received, &data)).await
    }

    async fn hash_file(&self, path: &Path) -> AppResult<StoredFile> {
        let path = path.to_path_buf();
        blocking(move || hash_blocking(&path)).await
    }

    async fn commit_part(&self, project: ProjectId, name: &str, dest: &Path) -> AppResult<()> {
        let part = self.part(project, name)?;
        let dest = dest.to_path_buf();
        blocking(move || commit_blocking(&part, &dest)).await
    }

    async fn delete_part(&self, project: ProjectId, name: &str) -> AppResult<()> {
        let path = self.part(project, name)?;
        blocking(move || remove_if_present(&path)).await
    }

    async fn read_range(&self, path: &Path, offset: u64, max: usize) -> AppResult<Vec<u8>> {
        let path = path.to_path_buf();
        blocking(move || read_blocking(&path, offset, max)).await
    }

    async fn resolve_in_root(&self, root: &Path, relative: &str) -> AppResult<ResolvedPath> {
        let root = root.to_path_buf();
        let relative = relative.to_owned();
        blocking(move || crate::transfer_path::resolve(&root, &relative)).await
    }

    async fn zip_dir(
        &self,
        project: ProjectId,
        name: &str,
        dir: &Path,
        limit: u64,
    ) -> AppResult<ZipSummary> {
        let part = self.part(project, name)?;
        let dir = dir.to_path_buf();
        blocking(move || {
            let result = crate::transfer_zip::zip_blocking(&dir, &part, limit);
            if result.is_err() {
                let _ = fs::remove_file(&part);
            }
            result
        })
        .await
    }

    async fn sweep_zips(&self, max_age: Duration) -> AppResult<u32> {
        let root = self.projects_root.clone();
        blocking(move || Ok(sweep_blocking(&root, max_age))).await
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|err| AppError::Runtime(format!("transfer task join: {err}")))?
}

pub(crate) fn io(what: &str, path: &Path, err: &std::io::Error) -> AppError {
    if err.kind() == std::io::ErrorKind::NotFound {
        return AppError::NotFound {
            entity: "file",
            id: path.display().to_string(),
        };
    }
    AppError::Runtime(format!("{what} {}: {err}", path.display()))
}

fn append_blocking(path: &Path, received: u64, data: &[u8]) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| io("create partial dir", parent, &err))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|err| io("open part", path, &err))?;
    let len = file
        .metadata()
        .map_err(|err| io("stat part", path, &err))?
        .len();
    if len < received {
        return Err(AppError::Conflict("upload data is missing".into()));
    }
    // A crash between the write and the persisted count leaves a tail; cut it off.
    file.set_len(received)
        .map_err(|err| io("cut part", path, &err))?;
    file.seek(SeekFrom::Start(received))
        .map_err(|err| io("seek part", path, &err))?;
    file.write_all(data)
        .map_err(|err| io("write part", path, &err))?;
    file.sync_data().map_err(|err| io("sync part", path, &err))
}

fn hash_blocking(path: &Path) -> AppResult<StoredFile> {
    let mut file = File::open(path).map_err(|err| io("open", path, &err))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; HASH_BUF];
    let mut size = 0_u64;
    loop {
        let n = file.read(&mut buf).map_err(|err| io("read", path, &err))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        size += u64::try_from(n).unwrap_or(0);
    }
    Ok(StoredFile {
        sha256: hex::encode(hasher.finalize()),
        size,
    })
}

fn commit_blocking(part: &Path, dest: &Path) -> AppResult<()> {
    fs::metadata(part).map_err(|err| io("stat part", part, &err))?;
    if dest.is_file() {
        return remove_if_present(part);
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|err| io("create store dir", parent, &err))?;
    }
    fs::rename(part, dest).map_err(|err| io("move part to", dest, &err))
}

fn read_blocking(path: &Path, offset: u64, max: usize) -> AppResult<Vec<u8>> {
    let mut file = File::open(path).map_err(|err| io("open", path, &err))?;
    file.seek(SeekFrom::Start(offset))
        .map_err(|err| io("seek", path, &err))?;
    let mut data = Vec::new();
    file.take(u64::try_from(max).unwrap_or(u64::MAX))
        .read_to_end(&mut data)
        .map_err(|err| io("read", path, &err))?;
    Ok(data)
}

fn remove_if_present(path: &Path) -> AppResult<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(io("delete", path, &err)),
    }
}

/// Removes `*.zip` parts older than `max_age`; failures on single files are skipped.
fn sweep_blocking(projects_root: &Path, max_age: Duration) -> u32 {
    let Some(cutoff) = SystemTime::now().checked_sub(max_age) else {
        return 0;
    };
    let mut removed = 0_u32;
    let Ok(projects) = fs::read_dir(projects_root) else {
        return 0;
    };
    for project in projects.flatten() {
        let partial = project.path().join("attachments").join("partial");
        let Ok(entries) = fs::read_dir(&partial) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let old = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .is_ok_and(|at| at < cutoff);
            if old
                && path.extension().is_some_and(|ext| ext == "zip")
                && fs::remove_file(&path).is_ok()
            {
                removed += 1;
            }
        }
    }
    removed
}
