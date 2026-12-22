//! Copy mode: one map from every archived id to a fresh one.

use kas_app::ports::IdGen;
use kas_domain::ProjectId;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

/// Rewrites every id found in a row through one map, so references stay consistent.
pub(super) struct IdMap {
    ids: Arc<dyn IdGen>,
    map: HashMap<String, String>,
}

impl IdMap {
    pub(super) fn new(ids: Arc<dyn IdGen>) -> Self {
        Self {
            ids,
            map: HashMap::new(),
        }
    }

    /// The new id for `old`, created on first use.
    pub(super) fn id_for(&mut self, old: &str) -> String {
        if let Some(found) = self.map.get(old) {
            return found.clone();
        }
        let fresh = self.ids.next_uuid().to_string();
        self.map.insert(old.to_owned(), fresh.clone());
        fresh
    }

    /// Replaces every id-shaped string (values and object keys) in `value`.
    pub(super) fn rewrite(&mut self, value: &mut Value) {
        match value {
            Value::String(text) if is_id(text) => *text = self.id_for(text),
            Value::Array(items) => items.iter_mut().for_each(|item| self.rewrite(item)),
            Value::Object(object) => {
                let mut renamed = Map::with_capacity(object.len());
                for (key, mut item) in std::mem::take(object) {
                    self.rewrite(&mut item);
                    let key = if is_id(&key) { self.id_for(&key) } else { key };
                    renamed.insert(key, item);
                }
                *object = renamed;
            }
            _ => {}
        }
    }
}

fn is_id(text: &str) -> bool {
    text.len() == 36 && text.parse::<ProjectId>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_app::testing::SequentialIdGen;
    use serde_json::json;

    const A: &str = "00000000-0000-0000-0000-00000000000a";

    #[test]
    fn the_same_id_maps_to_the_same_new_id_everywhere() {
        let mut map = IdMap::new(Arc::new(SequentialIdGen::default()));
        let mut row = json!({ "id": A, "refs": [A, "plain text"], "nested": { A: A } });
        map.rewrite(&mut row);
        let new = row["id"].as_str().unwrap_or_default().to_owned();
        assert_ne!(new, A);
        assert_eq!(row["refs"][0], new);
        assert_eq!(row["refs"][1], "plain text");
        assert_eq!(row["nested"][&new], new);
    }
}
