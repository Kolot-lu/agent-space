//! Incremental code-map refresh from git (`refresh_index`) and symbol chunks.

use super::MemoryService;
use super::lookup_project;
use super::service::IndexReport;
use crate::ports::CodeIndexer;
use crate::{AppError, AppEvent, AppResult};
use kas_domain::{BlobHash, Chunk, ChunkSource, FileIndex, ProjectId, Repo, SearchKind, Symbol};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use time::OffsetDateTime;

/// Cap on source bytes passed to the indexer (`RepoFiles::read`).
const MAX_INDEX_BYTES: u64 = 512 * 1024;

struct RepoPass<'a> {
    project: ProjectId,
    repo: &'a Repo,
    known: &'a HashMap<String, FileIndex>,
}

impl MemoryService {
    /// Re-indexes files whose git blob hash changed and drops files that left the tree.
    ///
    /// Unchanged blobs are skipped. After any add, change or removal the whole project's
    /// symbols are re-ranked. Completes even when every file is skipped.
    ///
    /// # Errors
    /// Returns [`AppError::NotFound`] for an unknown project, or port and indexer failures.
    pub async fn refresh_index(&self, project: ProjectId) -> AppResult<IndexReport> {
        let started = self.deps.clock.now();
        let loaded = lookup_project(&self.deps, project).await?;
        let known = files_by_path(self.memory.code_map.files(project).await?);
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
            self.refresh_file(pass, &stored, path, blob, report).await?;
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
        let keys = chunk_keys_for_paths(pass.known, &gone);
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
        let Some(file) =
            index_on_pool(self.memory.indexer.clone(), path.clone(), source, blob).await?
        else {
            return Ok(());
        };
        self.save_indexed(pass, file, report).await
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
        let stale = pass.known.get(&file.path).map_or_default(symbol_chunk_keys);
        if !stale.is_empty() {
            self.memory
                .search
                .remove_chunks(pass.project, &stale)
                .await?;
        }
        let chunks = symbol_chunks(&file);
        if !chunks.is_empty() {
            self.memory
                .search
                .upsert_chunks(pass.project, &chunks)
                .await?;
        }
        report.files_indexed = report.files_indexed.saturating_add(1);
        report.symbols = report
            .symbols
            .saturating_add(u64::try_from(file.symbols.len()).unwrap_or(u64::MAX));
        Ok(())
    }

    async fn rerank(&self, project: ProjectId) -> AppResult<()> {
        let files = self.memory.code_map.files(project).await?;
        let ranks = self.memory.indexer.rank(&files);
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

fn files_by_path(files: Vec<FileIndex>) -> HashMap<String, FileIndex> {
    files
        .into_iter()
        .map(|file| (file.path.clone(), file))
        .collect()
}

fn blob_map(entries: Vec<(String, BlobHash)>) -> HashMap<String, BlobHash> {
    entries.into_iter().collect()
}

fn symbol_chunks(file: &FileIndex) -> Vec<Chunk> {
    file.symbols
        .iter()
        .map(|symbol| symbol_chunk(&file.blob, symbol))
        .collect()
}

fn symbol_chunk(blob: &BlobHash, symbol: &Symbol) -> Chunk {
    Chunk {
        key: format!("sym:{}:{}", blob.as_str(), symbol.qualified),
        kind: SearchKind::Symbol,
        source: ChunkSource::Symbol {
            path: symbol.path.clone(),
            qualified: symbol.qualified.clone(),
        },
        path: Some(symbol.path.clone()),
        title: symbol.qualified.clone(),
        text: symbol_text(symbol),
    }
}

fn symbol_text(symbol: &Symbol) -> String {
    let mut parts = vec![symbol.signature.as_str()];
    if let Some(doc) = symbol.doc.as_deref() {
        parts.push(doc);
    }
    parts.push(symbol.body.as_str());
    parts.join("\n")
}

fn symbol_chunk_keys(file: &FileIndex) -> Vec<String> {
    file.symbols
        .iter()
        .map(|symbol| format!("sym:{}:{}", file.blob.as_str(), symbol.qualified))
        .collect()
}

fn chunk_keys_for_paths(known: &HashMap<String, FileIndex>, paths: &[String]) -> Vec<String> {
    paths
        .iter()
        .flat_map(|path| known.get(path).map_or_default(symbol_chunk_keys))
        .collect()
}

fn elapsed_ms(started: OffsetDateTime, ended: OffsetDateTime) -> u64 {
    let millis = (ended - started).whole_milliseconds().max(0);
    u64::try_from(millis).unwrap_or(u64::MAX)
}
