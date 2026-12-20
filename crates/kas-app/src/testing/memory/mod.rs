//! In-memory fakes for project-memory ports.

mod code_map;
mod embedder;
mod fakes;
mod fixture;
mod indexer;
mod plan_fixture;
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
pub use plan_fixture::{save_plan_node, save_plan_phase, save_plan_task};
pub use records::InMemoryMemoryRepo;
pub use repo_files::FakeRepoFiles;
pub use search::InMemorySearchIndex;
pub use summaries::InMemorySummaryRepo;
pub use summarizer::FakeSummarizer;
