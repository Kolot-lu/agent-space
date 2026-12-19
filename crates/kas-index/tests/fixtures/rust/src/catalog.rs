/// A named item stored in the catalog.
pub struct Item {
    /// Display name.
    pub name: String,
}

/// Looks up an item by name.
pub fn find_item(name: &str) -> Option<Item> {
    crate::store::Store::open().get(name)
}
