//! Text mapping for [`super::MemoryRecord`].

use super::record::MemoryRecord;

impl MemoryRecord {
    /// Maps title, body and tags through `f`. Ids and timestamps stay unchanged.
    #[must_use]
    pub fn map_text(mut self, mut f: impl FnMut(String) -> String) -> Self {
        self.title = f(self.title);
        self.body = f(self.body);
        self.tags = self.tags.into_iter().map(&mut f).collect();
        self
    }
}
