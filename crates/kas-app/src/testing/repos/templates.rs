//! In-memory [`TemplateRepo`] and a placeholder scrubber for service tests.

use crate::AppResult;
use crate::ports::{PlaceholderScrubber, StoredTemplate, TemplateRepo};
use crate::testing::util::lock;
use kas_domain::Redactor;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// In-memory imported-template store.
#[derive(Default)]
pub struct FakeTemplateRepo {
    rows: Mutex<Vec<StoredTemplate>>,
}

impl FakeTemplateRepo {
    /// Empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait::async_trait]
impl TemplateRepo for FakeTemplateRepo {
    async fn list(&self) -> AppResult<Vec<StoredTemplate>> {
        let mut rows = lock(&self.rows).clone();
        rows.sort_by(|a, b| b.imported_at.cmp(&a.imported_at).then(a.id.cmp(&b.id)));
        Ok(rows)
    }

    async fn get(&self, id: &str) -> AppResult<Option<StoredTemplate>> {
        Ok(lock(&self.rows).iter().find(|row| row.id == id).cloned())
    }

    async fn save(&self, template: &StoredTemplate) -> AppResult<()> {
        let mut rows = lock(&self.rows);
        rows.retain(|row| row.id != template.id);
        rows.push(template.clone());
        Ok(())
    }

    async fn delete(&self, id: &str) -> AppResult<()> {
        lock(&self.rows).retain(|row| row.id != id);
        Ok(())
    }
}

/// Stand-in for the archive scrubber: vault references become placeholders and known
/// values inside strings are masked. The real rewriting is checked against the daemon.
#[derive(Default)]
pub struct FakeScrubber;

impl PlaceholderScrubber for FakeScrubber {
    fn scrub(
        &self,
        _file: &str,
        redactor: Option<&Redactor>,
        names_by_id: &BTreeMap<String, String>,
        value: &mut Value,
    ) {
        walk(redactor, names_by_id, value);
    }
}

fn walk(redactor: Option<&Redactor>, names: &BTreeMap<String, String>, value: &mut Value) {
    match value {
        Value::Object(map) => {
            if map.get("type").and_then(Value::as_str) == Some("secret")
                && let Some(id) = map.get("id").and_then(Value::as_str)
            {
                let name = names.get(id).map_or(id, String::as_str);
                *value = json!({ "$secret": name });
            } else if !(map.len() == 1 && map.contains_key("$secret")) {
                map.values_mut()
                    .for_each(|item| walk(redactor, names, item));
            }
        }
        Value::Array(items) => items
            .iter_mut()
            .for_each(|item| walk(redactor, names, item)),
        Value::String(text) => {
            if let Some(redactor) = redactor {
                *text = redactor.redact(text).into_owned();
            }
        }
        _ => {}
    }
}
