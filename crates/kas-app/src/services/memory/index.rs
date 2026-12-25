//! Incremental code-map refresh from git (`refresh_index`) and symbol chunks.

use super::MemoryService;
use super::index_chunks::{
    chunk_keys_for_paths, migration_pairs, stale_keys, stamp_repo, symbol_chunk_keys, symbol_chunks,
};
use super::lookup_project;
use super::service::IndexReport;
use crate::ports::CodeIndexer;
use crate::{AppError, AppEvent, AppResult};
use kas_domain::{BlobHash, FileIndex, ProjectId, Repo, RepoId};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use time::OffsetDateTime;

/// Cap on source bytes passed to the indexer (`RepoFiles::read`).
const MAX_INDEX_BYTES: u64 = 512 * 1024;

struct RepoPass<'a> {
    project: ProjectId,
    repo: &'a Repo,
    known: &'a HashMap<(RepoId, String), FileIndex>,
}

impl MemoryService {
    /// Re-indexes files whose git blob hash changed and drops files that left the tree.
    ///
    /// Unchanged blobs are skipped unless their symbol chunks still use the pre-repo key
    /// form; those chunks are rewritten in place. After any add, change or removal the
    /// project's symbols are re-ranked per repository.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] for an unknown project, or port and indexer failures.
    pub async fn refresh_index(&self, project: ProjectId) -> AppResult<IndexReport> {
        let started = self.deps.clock.now();
        let loaded = lookup_project(&self.deps, project).await?;
        let known = files_by_repo_path(self.memory.code_map.files(project).await?);
        let mut report = IndexReport::default();
        for repo in loaded.repos() {
            let pass = RepoPass {
                project: loaded.id(),
                repo,
                known: &known,
            };
            self.refresh_repo(&pass, &mut report).await?;
        }
        if report.files_indexed > 0 || report.files_removed > 0 {
            self.rerank(project).await?;
        }
        report.took_ms = elapsed_ms(started, self.deps.clock.now());
        self.mark_indexed(project, self.deps.clock.now());
        if report.files_indexed.saturating_add(report.files_removed) > 0 {
            self.deps.bus.publish(AppEvent::MemoryChanged { project });
        }
        Ok(report)
    }

    async fn refresh_repo(&self, pass: &RepoPass<'_>, report: &mut IndexReport) -> AppResult<()> {
        let tracked = self.supported_tracked(pass.repo).await?;
        let stored = blob_map(
            self.memory
                .code_map
                .file_blobs(pass.project, pass.repo.id())
                .await?,
        );
        self.drop_untracked(pass, &stored, &tracked, report).await?;
        for (path, blob) in tracked {
            let shown = path.clone();
            if let Err(error) = self.refresh_file(pass, &stored, path, blob, report).await {
                tracing::warn!(
                    project = %pass.project,
                    repo = %pass.repo.id(),
                    path = %shown,
                    %error,
                    "code map skipped a file"
                );
                report.files_failed = report.files_failed.saturating_add(1);
            }
        }
        Ok(())
    }

    async fn supported_tracked(&self, repo: &Repo) -> AppResult<Vec<(String, BlobHash)>> {
        let listed = self.memory.files.tracked(repo.path()).await?;
        Ok(listed
            .into_iter()
            .filter(|(path, _)| self.memory.indexer.language_of(path).is_some())
            .collect())
    }

    async fn drop_untracked(
        &self,
        pass: &RepoPass<'_>,
        stored: &HashMap<String, BlobHash>,
        tracked: &[(String, BlobHash)],
        report: &mut IndexReport,
    ) -> AppResult<()> {
        let live: HashSet<&str> = tracked.iter().map(|(path, _)| path.as_str()).collect();
        let gone: Vec<String> = stored
            .keys()
            .filter(|path| !live.contains(path.as_str()))
            .cloned()
            .collect();
        if gone.is_empty() {
            return Ok(());
        }
        self.memory
            .code_map
            .remove_files(pass.project, pass.repo.id(), &gone)
            .await?;
        let keys = chunk_keys_for_paths(pass.known, pass.repo.id(), &gone);
        if !keys.is_empty() {
            self.memory
                .search
                .remove_chunks(pass.project, &keys)
                .await?;
        }
        report.files_removed = report
            .files_removed
            .saturating_add(u64::try_from(gone.len()).unwrap_or(u64::MAX));
        Ok(())
    }

    async fn refresh_file(
        &self,
        pass: &RepoPass<'_>,
        stored: &HashMap<String, BlobHash>,
        path: String,
        blob: BlobHash,
        report: &mut IndexReport,
    ) -> AppResult<()> {
        if stored.get(&path) == Some(&blob) {
            self.rewrite_missing_chunks(pass, &path).await?;
            report.files_unchanged = report.files_unchanged.saturating_add(1);
            return Ok(());
        }
        let Some(source) = self
            .memory
            .files
            .read(pass.repo.path(), &path, MAX_INDEX_BYTES)
            .await?
        else {
            return Ok(());
        };
        let Some(mut file) =
            index_on_pool(self.memory.indexer.clone(), path.clone(), source, blob).await?
        else {
            return Ok(());
        };
        stamp_repo(&mut file, pass.repo.id());
        self.save_indexed(pass, file, report).await
    }

    /// Moves an unchanged file's chunks to the current key form when they are missing.
    async fn rewrite_missing_chunks(&self, pass: &RepoPass<'_>, path: &str) -> AppResult<()> {
        let Some(file) = pass.known.get(&(pass.repo.id(), path.to_owned())) else {
            return Ok(());
        };
        let wanted = symbol_chunk_keys(file);
        if wanted.is_empty() {
            return Ok(());
        }
        let present = self.memory.search.chunks(pass.project, &wanted).await?;
        if present.len() == wanted.len() {
            return Ok(());
        }
        self.sync_chunks(pass.project, Some(file), file).await
    }

    async fn save_indexed(
        &self,
        pass: &RepoPass<'_>,
        file: FileIndex,
        report: &mut IndexReport,
    ) -> AppResult<()> {
        self.memory
            .code_map
            .save_file(pass.project, pass.repo.id(), &file)
            .await?;
        let previous = pass.known.get(&(pass.repo.id(), file.path.clone()));
        self.sync_chunks(pass.project, previous, &file).await?;
        report.files_indexed = report.files_indexed.saturating_add(1);
        report.symbols = report
            .symbols
            .saturating_add(u64::try_from(file.symbols.len()).unwrap_or(u64::MAX));
        Ok(())
    }

    /// Writes `file`'s symbol chunks. Chunks of symbols `previous` already had are renamed
    /// first, so their vectors survive; only symbols whose text changed are embedded again.
    async fn sync_chunks(
        &self,
        project: ProjectId,
        previous: Option<&FileIndex>,
        file: &FileIndex,
    ) -> AppResult<()> {
        let search = &self.memory.search;
        if let Some(previous) = previous {
            let pairs = migration_pairs(previous, file);
            if !pairs.is_empty() {
                search.rekey_chunks(project, &pairs).await?;
            }
        }
        let chunks = symbol_chunks(file);
        if !chunks.is_empty() {
            search.upsert_chunks(project, &chunks).await?;
        }
        let stale = previous.map_or_else(Vec::new, |previous| stale_keys(previous, file));
        if !stale.is_empty() {
            search.remove_chunks(project, &stale).await?;
        }
        Ok(())
    }

    async fn rerank(&self, project: ProjectId) -> AppResult<()> {
        let files = self.memory.code_map.files(project).await?;
        let mut by_repo: HashMap<RepoId, Vec<FileIndex>> = HashMap::new();
        for file in files {
            if let Some(repo) = file.repo {
                by_repo.entry(repo).or_default().push(file);
            }
        }
        let mut ranks = Vec::new();
        for (repo, repo_files) in by_repo {
            for (path, qualified, rank) in self.memory.indexer.rank(&repo_files) {
                ranks.push((repo, path, qualified, rank));
            }
        }
        self.memory.code_map.set_ranks(project, &ranks).await
    }
}

async fn index_on_pool(
    indexer: Arc<dyn CodeIndexer>,
    path: String,
    source: String,
    blob: BlobHash,
) -> AppResult<Option<FileIndex>> {
    tokio::task::spawn_blocking(move || indexer.index_file(&path, &source, blob))
        .await
        .map_err(|error| AppError::Runtime(error.to_string()))?
}

fn files_by_repo_path(files: Vec<FileIndex>) -> HashMap<(RepoId, String), FileIndex> {
    files
        .into_iter()
        .filter_map(|file| file.repo.map(|repo| ((repo, file.path.clone()), file)))
        .collect()
}

fn blob_map(entries: Vec<(String, BlobHash)>) -> HashMap<String, BlobHash> {
    entries.into_iter().collect()
}

fn elapsed_ms(started: OffsetDateTime, ended: OffsetDateTime) -> u64 {
    let millis = (ended - started).whole_milliseconds().max(0);
    u64::try_from(millis).unwrap_or(u64::MAX)
}
