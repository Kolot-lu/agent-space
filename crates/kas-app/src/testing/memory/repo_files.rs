//! Scripted [`RepoFiles`](crate::ports::RepoFiles).

use crate::AppResult;
use crate::ports::RepoFiles;
use crate::testing::util::lock;
use kas_domain::BlobHash;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

/// Scripted tracked files, contents and tree hashes.
#[derive(Default)]
pub struct FakeRepoFiles {
    tracked: Mutex<Vec<(String, BlobHash)>>,
    contents: Mutex<HashMap<String, String>>,
    trees: Mutex<HashMap<String, String>>,
    subjects: Mutex<Vec<String>>,
}

impl FakeRepoFiles {
    /// Empty script.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the tracked-file list.
    pub fn set_tracked(&self, files: Vec<(String, BlobHash)>) {
        *lock(&self.tracked) = files;
    }

    /// Replaces the tracked-file list with `paths`, all sharing one blob id.
    ///
    /// # Errors
    /// Never in practice: the shared blob id is a valid constant.
    pub fn set_tracked_paths(&self, paths: &[&str]) -> AppResult<()> {
        let blob = BlobHash::new("a".repeat(40))?;
        self.set_tracked(
            paths
                .iter()
                .map(|path| ((*path).to_owned(), blob.clone()))
                .collect(),
        );
        Ok(())
    }

    /// Sets file contents for [`RepoFiles::read`].
    pub fn set_content(&self, path: impl Into<String>, content: impl Into<String>) {
        lock(&self.contents).insert(path.into(), content.into());
    }

    /// Sets the commit subjects returned by [`RepoFiles::log_subjects`].
    pub fn set_subjects(&self, subjects: Vec<String>) {
        *lock(&self.subjects) = subjects;
    }

    /// Sets the tree hash of `dir`.
    pub fn set_tree_hash(&self, dir: impl Into<String>, hash: impl Into<String>) {
        lock(&self.trees).insert(dir.into(), hash.into());
    }
}

#[async_trait::async_trait]
impl RepoFiles for FakeRepoFiles {
    async fn tracked(&self, _root: &Path) -> AppResult<Vec<(String, BlobHash)>> {
        Ok(lock(&self.tracked).clone())
    }

    async fn read(&self, _root: &Path, path: &str, max_bytes: u64) -> AppResult<Option<String>> {
        let contents = lock(&self.contents);
        let Some(text) = contents.get(path) else {
            return Ok(None);
        };
        if u64::try_from(text.len()).unwrap_or(u64::MAX) > max_bytes {
            return Ok(None);
        }
        Ok(Some(text.clone()))
    }

    async fn tree_hash(&self, _root: &Path, dir: &str) -> AppResult<Option<String>> {
        Ok(lock(&self.trees).get(dir).cloned())
    }

    async fn log_subjects(&self, _root: &Path, limit: usize) -> AppResult<Vec<String>> {
        Ok(lock(&self.subjects).iter().take(limit).cloned().collect())
    }
}
