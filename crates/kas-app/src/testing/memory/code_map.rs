//! In-memory [`CodeMapRepo`](crate::ports::CodeMapRepo).

use crate::AppResult;
use crate::ports::CodeMapRepo;
use crate::testing::util::lock;
use kas_domain::{BlobHash, FileIndex, ProjectId, RepoId, Symbol};
use std::collections::HashMap;
use std::sync::Mutex;

type FileKey = (ProjectId, RepoId, String);

/// In-memory code-map store.
#[derive(Default)]
pub struct InMemoryCodeMapRepo {
    files: Mutex<HashMap<FileKey, FileIndex>>,
}

impl InMemoryCodeMapRepo {
    /// Empty code-map store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl CodeMapRepo for InMemoryCodeMapRepo {
    async fn file_blobs(
        &self,
        project: ProjectId,
        repo: RepoId,
    ) -> AppResult<Vec<(String, BlobHash)>> {
        let files = lock(&self.files);
        let mut blobs: Vec<(String, BlobHash)> = files
            .iter()
            .filter(|((proj, repo_id, _), _)| *proj == project && *repo_id == repo)
            .map(|((_, _, path), file)| (path.clone(), file.blob.clone()))
            .collect();
        blobs.sort_by(|left, right| left.0.cmp(&right.0));
        Ok(blobs)
    }

    async fn save_file(&self, project: ProjectId, repo: RepoId, file: &FileIndex) -> AppResult<()> {
        lock(&self.files).insert((project, repo, file.path.clone()), file.clone());
        Ok(())
    }

    async fn remove_files(
        &self,
        project: ProjectId,
        repo: RepoId,
        paths: &[String],
    ) -> AppResult<()> {
        let mut files = lock(&self.files);
        for path in paths {
            files.remove(&(project, repo, path.clone()));
        }
        Ok(())
    }

    async fn files(&self, project: ProjectId) -> AppResult<Vec<FileIndex>> {
        let files = lock(&self.files);
        let mut items: Vec<FileIndex> = files
            .iter()
            .filter(|((proj, _, _), _)| *proj == project)
            .map(|(_, file)| file.clone())
            .collect();
        items.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(items)
    }

    async fn set_ranks(
        &self,
        project: ProjectId,
        ranks: &[(String, String, f64)],
    ) -> AppResult<()> {
        let mut files = lock(&self.files);
        for ((proj, _, path), file) in files.iter_mut() {
            if *proj != project {
                continue;
            }
            for symbol in &mut file.symbols {
                if let Some((_, _, rank)) = ranks.iter().find(|(rank_path, qualified, _)| {
                    rank_path == path && qualified == &symbol.qualified
                }) {
                    symbol.rank = *rank;
                }
            }
        }
        Ok(())
    }

    async fn symbols(
        &self,
        project: ProjectId,
        path_prefix: Option<&str>,
        limit: usize,
    ) -> AppResult<Vec<Symbol>> {
        let files = lock(&self.files);
        let mut symbols: Vec<Symbol> = files
            .iter()
            .filter(|((proj, _, _), _)| *proj == project)
            .flat_map(|(_, file)| file.symbols.iter().cloned())
            .filter(|symbol| path_prefix.is_none_or(|prefix| symbol.path.starts_with(prefix)))
            .collect();
        symbols.sort_by(|left, right| {
            right
                .rank
                .partial_cmp(&left.rank)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| left.path.cmp(&right.path))
                .then_with(|| left.line_start.cmp(&right.line_start))
        });
        symbols.truncate(limit);
        Ok(symbols)
    }
}
