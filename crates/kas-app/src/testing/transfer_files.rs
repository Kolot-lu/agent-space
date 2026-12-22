//! In-memory [`TransferFiles`](crate::ports::TransferFiles) fake.

use crate::ports::{ResolvedPath, StoredFile, TransferFiles, ZipSummary};
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::ProjectId;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

#[derive(Default)]
struct State {
    files: BTreeMap<PathBuf, Vec<u8>>,
    dirs: BTreeSet<PathBuf>,
    skipped_links: u32,
}

/// In-memory part files, project files and folders for transfer tests.
///
/// Files are keyed by absolute path. A folder "zip" is the concatenation of the files under it,
/// which is enough to check sizes, hashes and cleanup.
#[derive(Default)]
pub struct FakeTransferFiles {
    state: Mutex<State>,
}

impl FakeTransferFiles {
    /// Empty file system.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Puts a file at `path`.
    pub fn put_file(&self, path: impl Into<PathBuf>, bytes: &[u8]) {
        lock(&self.state).files.insert(path.into(), bytes.to_vec());
    }

    /// Marks `path` as a folder.
    pub fn put_dir(&self, path: impl Into<PathBuf>) {
        lock(&self.state).dirs.insert(path.into());
    }

    /// Number of symlinks the next zips report as skipped.
    pub fn set_skipped_links(&self, count: u32) {
        lock(&self.state).skipped_links = count;
    }

    /// Bytes stored at `path`, if any.
    #[must_use]
    pub fn file(&self, path: &Path) -> Option<Vec<u8>> {
        lock(&self.state).files.get(path).cloned()
    }

    /// Number of files whose path is under `dir` (part files of a project, for example).
    #[must_use]
    pub fn count_under(&self, dir: &Path) -> usize {
        lock(&self.state)
            .files
            .keys()
            .filter(|path| path.starts_with(dir))
            .count()
    }
}

#[async_trait::async_trait]
impl TransferFiles for FakeTransferFiles {
    fn part_path(&self, project: ProjectId, name: &str) -> PathBuf {
        PathBuf::from(format!("/fake/{project}/partial/{name}"))
    }

    async fn part_len(&self, project: ProjectId, name: &str) -> AppResult<u64> {
        let path = self.part_path(project, name);
        let len = lock(&self.state).files.get(&path).map_or(0, Vec::len);
        Ok(u64::try_from(len).unwrap_or(u64::MAX))
    }

    async fn append_part(
        &self,
        project: ProjectId,
        name: &str,
        received: u64,
        data: &[u8],
    ) -> AppResult<()> {
        let path = self.part_path(project, name);
        let mut state = lock(&self.state);
        let part = state.files.entry(path).or_default();
        let keep = usize::try_from(received).unwrap_or(usize::MAX);
        if part.len() < keep {
            return Err(AppError::Conflict("upload data is missing".into()));
        }
        part.truncate(keep);
        part.extend_from_slice(data);
        Ok(())
    }

    async fn hash_file(&self, path: &Path) -> AppResult<StoredFile> {
        let bytes = lock(&self.state)
            .files
            .get(path)
            .cloned()
            .ok_or_else(|| missing(path))?;
        Ok(StoredFile {
            sha256: hex::encode(Sha256::digest(&bytes)),
            size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        })
    }

    async fn commit_part(&self, project: ProjectId, name: &str, dest: &Path) -> AppResult<()> {
        let path = self.part_path(project, name);
        let mut state = lock(&self.state);
        let bytes = state.files.remove(&path).ok_or_else(|| missing(&path))?;
        state.files.entry(dest.to_path_buf()).or_insert(bytes);
        Ok(())
    }

    async fn delete_part(&self, project: ProjectId, name: &str) -> AppResult<()> {
        let path = self.part_path(project, name);
        lock(&self.state).files.remove(&path);
        Ok(())
    }

    async fn read_range(&self, path: &Path, offset: u64, max: usize) -> AppResult<Vec<u8>> {
        let state = lock(&self.state);
        let bytes = state.files.get(path).ok_or_else(|| missing(path))?;
        let start = usize::try_from(offset)
            .unwrap_or(usize::MAX)
            .min(bytes.len());
        let end = start.saturating_add(max).min(bytes.len());
        Ok(bytes[start..end].to_vec())
    }

    async fn resolve_in_root(&self, root: &Path, relative: &str) -> AppResult<ResolvedPath> {
        let mut path = root.to_path_buf();
        for part in Path::new(relative).components() {
            match part {
                Component::Normal(name) => path.push(name),
                Component::CurDir => {}
                Component::ParentDir if path != root && path.starts_with(root) => {
                    path.pop();
                }
                _ => return Err(AppError::Validation("Path is outside the project".into())),
            }
        }
        let state = lock(&self.state);
        if state.dirs.contains(&path) {
            return Ok(ResolvedPath { path, is_dir: true });
        }
        if state.files.contains_key(&path) {
            return Ok(ResolvedPath {
                path,
                is_dir: false,
            });
        }
        Err(missing(&path))
    }

    async fn zip_dir(
        &self,
        project: ProjectId,
        name: &str,
        dir: &Path,
        limit: u64,
    ) -> AppResult<ZipSummary> {
        let mut state = lock(&self.state);
        let mut zip = Vec::new();
        let mut files = 0_u32;
        for (path, bytes) in &state.files {
            if path.starts_with(dir) {
                zip.extend_from_slice(bytes);
                files += 1;
            }
        }
        if u64::try_from(zip.len()).unwrap_or(u64::MAX) > limit {
            return Err(AppError::Validation("Folder is too large to zip".into()));
        }
        let skipped_links = state.skipped_links;
        state.files.insert(self.part_path(project, name), zip);
        Ok(ZipSummary {
            files,
            skipped_links,
        })
    }

    async fn sweep_zips(&self, _max_age: std::time::Duration) -> AppResult<u32> {
        let mut state = lock(&self.state);
        let zips: Vec<PathBuf> = state
            .files
            .keys()
            .filter(|path| path.extension().is_some_and(|ext| ext == "zip"))
            .cloned()
            .collect();
        for path in &zips {
            state.files.remove(path);
        }
        Ok(u32::try_from(zips.len()).unwrap_or(u32::MAX))
    }
}

fn missing(path: &Path) -> AppError {
    AppError::NotFound {
        entity: "file",
        id: path.display().to_string(),
    }
}
