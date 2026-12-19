//! Typed handles to every memory fake, for tests that need to seed or inspect them.

use super::{
    FakeCodeIndexer, FakeEmbedder, FakeRepoFiles, FakeSummarizer, InMemoryCodeMapRepo,
    InMemoryMemoryRepo, InMemorySearchIndex, InMemorySummaryRepo,
};
use crate::services::MemoryDeps;
use std::sync::Arc;

/// One instance of each memory fake; [`Self::deps`] hands the same instances to a service.
#[derive(Clone)]
pub struct MemoryFakes {
    /// Authored records.
    pub records: Arc<InMemoryMemoryRepo>,
    /// Derived code map.
    pub code_map: Arc<InMemoryCodeMapRepo>,
    /// Cached summaries.
    pub summaries: Arc<InMemorySummaryRepo>,
    /// Keyword and vector index.
    pub search: Arc<InMemorySearchIndex>,
    /// Deterministic hash embedder.
    pub embedder: Arc<FakeEmbedder>,
    /// Pre-seeded code indexer.
    pub indexer: Arc<FakeCodeIndexer>,
    /// Pre-seeded git file reads.
    pub files: Arc<FakeRepoFiles>,
    /// Echoing summarizer.
    pub summarizer: Arc<FakeSummarizer>,
}

impl MemoryFakes {
    /// Fresh, empty fakes.
    #[must_use]
    pub fn new() -> Self {
        Self {
            records: Arc::new(InMemoryMemoryRepo::new()),
            code_map: Arc::new(InMemoryCodeMapRepo::new()),
            summaries: Arc::new(InMemorySummaryRepo::new()),
            search: Arc::new(InMemorySearchIndex::new()),
            embedder: Arc::new(FakeEmbedder::new()),
            indexer: Arc::new(FakeCodeIndexer::new()),
            files: Arc::new(FakeRepoFiles::new()),
            summarizer: Arc::new(FakeSummarizer::new()),
        }
    }

    /// Port bundle sharing these fake instances.
    #[must_use]
    pub fn deps(&self) -> MemoryDeps {
        MemoryDeps {
            records: self.records.clone(),
            code_map: self.code_map.clone(),
            summaries: self.summaries.clone(),
            search: self.search.clone(),
            embedder: self.embedder.clone(),
            indexer: self.indexer.clone(),
            files: self.files.clone(),
            summarizer: self.summarizer.clone(),
        }
    }
}

impl Default for MemoryFakes {
    fn default() -> Self {
        Self::new()
    }
}
