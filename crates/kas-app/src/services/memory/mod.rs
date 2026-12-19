//! Project memory: ranking helpers, the port bundle and [`MemoryService`].

mod deps;
mod embed_queue;
mod index;
mod rank;
mod records;
mod search;
mod service;
mod views;

pub use deps::MemoryDeps;
pub use rank::{RRF_K, RecordMeta, ScoredChunk, apply_boosts, filter_live, rrf_merge};
pub use service::{IndexReport, MemoryService, MemoryStatus};

use super::lookup::load_project as lookup_project;
