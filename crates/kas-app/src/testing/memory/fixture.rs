//! Shared in-memory project used by summary tests.

use super::MemoryFakes;
use crate::ports::{CodeMapRepo, SearchIndex, SummaryRepo};
use crate::services::{MemoryService, ProjectService};
use crate::testing::{
    RecordingEventBus, monogram_new_project, rejecting_memory_deps, write_bare_git_dir,
};
use crate::{AppError, AppResult, Deps};
use kas_domain::{
    BlobHash, Chunk, FileIndex, Language, ModuleSummary, ProjectId, Repo, RepoId, Symbol,
    SymbolKind,
};
use std::path::PathBuf;
use std::sync::Arc;
use time::OffsetDateTime;
use uuid::Uuid;

/// Memory service plus fakes for one project that has a repository.
pub struct SummaryFixture {
    /// In-memory application dependencies.
    pub deps: Deps,
    /// Handles to the memory fakes.
    pub fakes: MemoryFakes,
    /// Service under test.
    pub service: Arc<MemoryService>,
    /// Project saved for this fixture.
    pub project: ProjectId,
    /// First repository of [`Self::project`].
    pub repo: RepoId,
    root: PathBuf,
}

impl SummaryFixture {
    /// Creates a project folder with a git root and empty memory fakes.
    ///
    /// # Errors
    /// Returns validation, domain, or storage failures from project create.
    pub async fn open(name: &str) -> AppResult<Self> {
        let bus = Arc::new(RecordingEventBus::new());
        let deps = rejecting_memory_deps(Arc::clone(&bus) as Arc<dyn crate::EventBus>);
        let fakes = MemoryFakes::new();
        let service = Arc::new(MemoryService::new(deps.clone(), fakes.deps()));
        let root = unique_git_root()?;
        let created = ProjectService::new(deps.clone())
            .create(monogram_new_project(name, root.clone()))
            .await?;
        let repo = created
            .repos()
            .first()
            .map(Repo::id)
            .ok_or_else(|| AppError::Validation("project has no repository".into()))?;
        Ok(Self {
            deps,
            fakes,
            service,
            project: created.id(),
            repo,
            root: created.root().to_path_buf(),
        })
    }

    /// Indexes one Rust function at `path`.
    ///
    /// # Errors
    /// Returns code-map storage failures.
    pub async fn save_function(&self, path: &str, signature: &str) -> AppResult<()> {
        self.fakes
            .index_rust_fn(self.project, self.repo, path, signature)
            .await
    }

    /// Sets the git tree hash of `path`.
    pub fn set_hash(&self, path: &str, hash: &str) {
        self.fakes.files.set_tree_hash(path, hash);
    }

    /// Stores a cached summary for `path`.
    ///
    /// # Errors
    /// Returns summary-repo storage failures.
    pub async fn save_summary(&self, path: &str, text: &str, hash: &str) -> AppResult<()> {
        self.fakes
            .cache_summary(self.project, self.repo, path, text, hash)
            .await
    }

    /// Search chunk written for a summary of `path` at `hash`, if present.
    ///
    /// # Errors
    /// Returns search-index failures.
    pub async fn summary_chunk(&self, path: &str, hash: &str) -> AppResult<Option<Chunk>> {
        let key = format!("sum:{}:{path}@{hash}", self.repo);
        Ok(self
            .fakes
            .search
            .chunks(self.project, &[key])
            .await?
            .into_iter()
            .next())
    }
}

impl Drop for SummaryFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl MemoryFakes {
    /// Indexes one Rust function into the in-memory code map.
    ///
    /// # Errors
    /// Returns code-map storage failures.
    pub async fn index_rust_fn(
        &self,
        project: ProjectId,
        repo: RepoId,
        path: &str,
        signature: &str,
    ) -> AppResult<()> {
        self.code_map
            .save_file(project, repo, &rust_fn_file(path, signature)?)
            .await
    }

    /// Stores a cached module summary.
    ///
    /// # Errors
    /// Returns summary-repo storage failures.
    pub async fn cache_summary(
        &self,
        project: ProjectId,
        repo: RepoId,
        path: &str,
        text: &str,
        hash: &str,
    ) -> AppResult<()> {
        self.summaries
            .save(&cached_summary(project, repo, path, text, hash))
            .await
    }
}

fn unique_git_root() -> AppResult<PathBuf> {
    let root = std::env::temp_dir().join(format!("kas-summary-{}", Uuid::now_v7()));
    std::fs::create_dir_all(&root).map_err(|err| AppError::Runtime(err.to_string()))?;
    write_bare_git_dir(&root, "main");
    Ok(root)
}

fn rust_fn_file(path: &str, signature: &str) -> AppResult<FileIndex> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let blob = BlobHash::new("ab".repeat(20))?;
    let mut symbol = blank_symbol();
    name.clone_into(&mut symbol.name);
    name.clone_into(&mut symbol.qualified);
    symbol.kind = SymbolKind::Function;
    path.clone_into(&mut symbol.path);
    symbol.repo = None;
    symbol.line_start = 1;
    symbol.line_end = 2;
    signature.clone_into(&mut symbol.signature);
    symbol.rank = 1.0;
    let mut file = blank_file(path, blob);
    file.symbols.push(symbol);
    Ok(file)
}

fn blank_symbol() -> Symbol {
    Symbol {
        rank: 0.0,
        body: String::new(),
        doc: None,
        signature: String::new(),
        line_end: 0,
        line_start: 0,
        path: String::new(),
        repo: None,
        kind: SymbolKind::Other,
        qualified: String::new(),
        name: String::new(),
    }
}

fn blank_file(path: &str, blob: BlobHash) -> FileIndex {
    FileIndex {
        references: Vec::new(),
        symbols: Vec::new(),
        language: Language::Rust,
        blob,
        repo: None,
        path: path.to_owned(),
    }
}

fn cached_summary(
    project: ProjectId,
    repo: RepoId,
    path: &str,
    text: &str,
    hash: &str,
) -> ModuleSummary {
    ModuleSummary {
        generated_at: OffsetDateTime::UNIX_EPOCH,
        source_hash: hash.to_owned(),
        text: text.to_owned(),
        path: path.to_owned(),
        repo,
        project,
    }
}
