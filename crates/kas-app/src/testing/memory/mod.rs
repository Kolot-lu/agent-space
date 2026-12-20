//! In-memory fakes for project-memory ports.

mod code_map;
mod embedder;
mod fakes;
mod fixture;
mod indexer;
mod records;
mod repo_files;
mod search;
mod summaries;
mod summarizer;

pub use code_map::InMemoryCodeMapRepo;
pub use embedder::FakeEmbedder;
pub use fakes::MemoryFakes;
pub use fixture::SummaryFixture;
pub use indexer::FakeCodeIndexer;
pub use records::InMemoryMemoryRepo;
pub use repo_files::FakeRepoFiles;
pub use search::InMemorySearchIndex;
pub use summaries::InMemorySummaryRepo;
pub use summarizer::FakeSummarizer;
