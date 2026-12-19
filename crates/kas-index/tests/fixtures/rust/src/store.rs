use crate::catalog::Item;

/// In-memory item store.
pub struct Store {
    items: Vec<Item>,
}

impl Store {
    /// Opens an empty store.
    pub fn open() -> Self {
        Self { items: Vec::new() }
    }

    /// Returns a stored item.
    pub fn get(&self, name: &str) -> Option<Item> {
        self.items.iter().find(|item| item.name == name).cloned()
    }
}
