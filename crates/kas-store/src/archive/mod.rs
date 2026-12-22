//! Project archive (`.agentspace`, format v1): streaming writer and directory reader.
//! SQL for export lives only here.

mod entities;
mod import;
mod manifest;
mod reader;
mod scrub;
mod writer;
mod zipout;

pub use import::{ArchiveRestorer, Upgrader};
pub use reader::ArchiveReader;
pub use scrub::ArchiveScrubber;
pub use writer::ArchiveWriter;

impl crate::Store {
    /// Archive importer sharing this store's connection; `ids` mints the ids of copies.
    #[must_use]
    pub fn archive_importer(
        &self,
        ids: std::sync::Arc<dyn kas_app::ports::IdGen>,
    ) -> ArchiveRestorer {
        ArchiveRestorer::new(self.db.clone(), ids)
    }
}
