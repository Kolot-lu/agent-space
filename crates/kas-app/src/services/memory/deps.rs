//! Port bundle for project memory (kept out of [`crate::Deps`]).

use crate::ports::{
    CodeIndexer, CodeMapRepo, Embedder, MemoryRepo, RepoFiles, SearchIndex, Summarizer, SummaryRepo,
};
use std::sync::Arc;

/// Ports used by memory and context services.
#[derive(Clone)]
pub struct MemoryDeps {
    /// Authored records.
    pub records: Arc<dyn MemoryRepo>,
    /// Derived code map.
    pub code_map: Arc<dyn CodeMapRepo>,
    /// Cached summaries.
    pub summaries: Arc<dyn SummaryRepo>,
    /// Keyword and vector index.
    pub search: Arc<dyn SearchIndex>,
    /// Embedding model.
    pub embedder: Arc<dyn Embedder>,
    /// Code indexer.
    pub indexer: Arc<dyn CodeIndexer>,
    /// Git file reads.
    pub files: Arc<dyn RepoFiles>,
    /// Module summarizer.
    pub summarizer: Arc<dyn Summarizer>,
}

#[cfg(feature = "testing")]
impl MemoryDeps {
    /// Wires every in-memory fake for tests.
    #[must_use]
    pub fn fake() -> Self {
        use crate::testing::memory::{
            FakeCodeIndexer, FakeEmbedder, FakeRepoFiles, FakeSummarizer, InMemoryCodeMapRepo,
            InMemoryMemoryRepo, InMemorySearchIndex, InMemorySummaryRepo,
        };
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
}
