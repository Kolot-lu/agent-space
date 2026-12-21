//! Project memory: authored records, derived code maps, search chunks and context packs.

mod budget;
mod code;
mod pack;
mod record;
mod record_text;
mod search;
mod validate;

pub use code::{
    BlobHash, CodeMapSlice, FileIndex, Language, ModuleSummary, SummaryView, Symbol, SymbolKind,
};
pub use pack::{ContextPack, PackItem, PackSection, PackSectionKind, PackSource, fit_pack};
pub use record::{MemoryKind, MemoryRecord, NewRecord, RecordLink, RecordStatus};
pub use search::{
    Chunk, ChunkSource, MemoryQuery, PlanRef, SearchHit, SearchKind, SearchMode, SearchResults,
    plan_text_hash,
};
