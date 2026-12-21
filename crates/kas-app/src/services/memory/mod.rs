//! Project memory: ranking helpers, the port bundle and [`MemoryService`].

mod deps;
mod embed_queue;
mod index;
mod index_chunks;
mod plan_chunks;
mod rank;
mod records;
mod search;
mod search_view;
mod semantic;
mod service;
mod summaries;
mod views;

pub use deps::MemoryDeps;
pub use rank::{RRF_K, RecordMeta, ScoredChunk, apply_boosts, filter_live, rrf_merge};
pub(crate) use records::persist_indexed;
pub(crate) use search::snippet;
pub use search_view::{MemoryHitView, MemorySearchPage};
pub use semantic::{SemanticModelInfo, SemanticSearchStatus};
pub use service::{IndexReport, MemoryService, MemoryStatus};
pub use summaries::AgentSummarizer;
pub(crate) use views::render_symbol;

use super::lookup::load_project as lookup_project;
