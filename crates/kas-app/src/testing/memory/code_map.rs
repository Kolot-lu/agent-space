//! In-memory [`CodeMapRepo`](crate::ports::CodeMapRepo).

use crate::ports::CodeMapRepo;
use crate::testing::util::lock;
use crate::{AppError, AppResult};
use kas_domain::{BlobHash, FileIndex, ProjectId, RepoId, Symbol};
use std::collections::{BTreeSet, HashMap, HashSet};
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

fn stamp(repo: RepoId, file: &FileIndex) -> FileIndex {
    let mut stored = file.clone();
    stored.repo = Some(repo);
    for symbol in &mut stored.symbols {
        symbol.repo = Some(repo);
    }
    stored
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
        let mut seen = HashSet::new();
        if let Some(symbol) = file
            .symbols
            .iter()
            .find(|symbol| !seen.insert(symbol.qualified.as_str()))
        {
            return Err(AppError::Storage(format!(
                "duplicate symbol `{}` in `{}`",
                symbol.qualified, file.path
            )));
        }
        lock(&self.files).insert((project, repo, file.path.clone()), stamp(repo, file));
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
        items.sort_by(|left, right| {
            left.path
                .cmp(&right.path)
                .then_with(|| left.repo.cmp(&right.repo))
        });
        Ok(items)
    }

    async fn set_ranks(
        &self,
        project: ProjectId,
        ranks: &[(RepoId, String, String, f64)],
    ) -> AppResult<()> {
        let mut files = lock(&self.files);
        for ((proj, repo, path), file) in files.iter_mut() {
            if *proj != project {
                continue;
            }
            for symbol in &mut file.symbols {
                if let Some((_, _, _, rank)) =
                    ranks.iter().find(|(rank_repo, rank_path, qualified, _)| {
                        rank_repo == repo && rank_path == path && qualified == &symbol.qualified
                    })
                {
                    symbol.rank = *rank;
                }
            }
        }
        Ok(())
    }

    async fn symbols(
        &self,
        project_id: ProjectId,
        repo_filter: Option<RepoId>,
        prefix: Option<&str>,
        max: usize,
    ) -> AppResult<Vec<Symbol>> {
        let files = lock(&self.files);
        let mut symbols: Vec<Symbol> = files
            .iter()
            .filter(|((proj, repo_id, _), _)| {
                *proj == project_id && repo_filter.is_none_or(|wanted| *repo_id == wanted)
            })
            .flat_map(|(_, file)| file.symbols.iter().cloned())
            .filter(|symbol| prefix.is_none_or(|value| symbol.path.starts_with(value)))
            .collect();
        symbols.sort_by(|left, right| {
            right
                .rank
                .partial_cmp(&left.rank)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| left.path.cmp(&right.path))
                .then_with(|| left.line_start.cmp(&right.line_start))
        });
        symbols.truncate(max);
        Ok(symbols)
    }

    async fn symbol_outlines(
        &self,
        project: ProjectId,
        repo: Option<RepoId>,
    ) -> AppResult<Vec<Symbol>> {
        let mut symbols = self.symbols(project, repo, None, usize::MAX).await?;
        for symbol in &mut symbols {
            symbol.body.clear();
        }
        Ok(symbols)
    }

    async fn top_folders(&self, project: ProjectId) -> AppResult<Vec<String>> {
        let files = lock(&self.files);
        let folders: BTreeSet<String> = files
            .iter()
            .filter(|((proj, _, _), file)| *proj == project && !file.symbols.is_empty())
            .filter_map(|((_, _, path), _)| path.split_once('/'))
            .map(|(top, _)| top.to_owned())
            .collect();
        Ok(folders.into_iter().collect())
    }
}
