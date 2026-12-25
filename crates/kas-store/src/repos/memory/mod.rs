//! SQLite implementations of the project-memory ports.

mod code_map;
mod code_map_sql;
mod names;
mod records;
mod search;
mod search_keys;
mod search_query;
mod summaries;
mod vectors;

pub use code_map::SqliteCodeMapRepo;
pub use records::SqliteMemoryRepo;
pub use search::SqliteSearchIndex;
pub use summaries::SqliteSummaryRepo;
pub(crate) use vectors::{existing_table, purge_project_vectors, store_one};
