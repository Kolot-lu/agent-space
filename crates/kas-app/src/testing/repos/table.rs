//! Shared in-memory table used by repository fakes.

use crate::AppError;
use std::collections::HashMap;
use std::hash::Hash;

pub(super) struct Table<K, V> {
    map: HashMap<K, V>,
}

impl<K, V> Default for Table<K, V> {
    fn default() -> Self {
        Self {
            map: HashMap::new(),
        }
    }
}

impl<K, V> Table<K, V>
where
    K: Eq + Hash,
    V: Clone,
{
    pub(super) fn get(&self, key: &K) -> Option<V> {
        self.map.get(key).cloned()
    }

    pub(super) fn upsert(&mut self, key: K, value: V) {
        self.map.insert(key, value);
    }

    pub(super) fn remove(&mut self, key: &K) -> Option<V> {
        self.map.remove(key)
    }

    pub(super) fn values(&self) -> impl Iterator<Item = &V> {
        self.map.values()
    }
}

pub(super) fn not_found(entity: &'static str, id: &impl ToString) -> AppError {
    AppError::NotFound {
        entity,
        id: id.to_string(),
    }
}
