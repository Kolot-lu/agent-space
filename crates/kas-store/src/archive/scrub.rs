//! Replaces secret-looking values with `{"$secret": NAME}` placeholders.

use kas_domain::Redactor;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const MARK_PREFIX: &str = "‹secret:";
const MARK_SUFFIX: char = '›';
const SECRET_NAME_HINTS: [&str; 7] = [
    "TOKEN",
    "SECRET",
    "PASSWORD",
    "PASSWD",
    "API_KEY",
    "APIKEY",
    "AUTHORIZATION",
];

/// Per-project placeholder rules.
pub(super) struct Scrub<'a> {
    redactor: Option<&'a Redactor>,
    names_by_id: BTreeMap<String, String>,
}

impl<'a> Scrub<'a> {
    pub(super) fn new(
        redactor: Option<&'a Redactor>,
        names_by_id: BTreeMap<String, String>,
    ) -> Self {
        Self {
            redactor,
            names_by_id,
        }
    }

    /// Rewrites `value` in place for entity `file`.
    pub(super) fn apply(&self, file: &str, value: &mut Value) {
        if file == "mcp_servers.jsonl" {
            for list in ["env", "headers"] {
                if let Some(Value::Array(bindings)) =
                    value.pointer_mut(&format!("/transport/{list}"))
                {
                    for binding in bindings {
                        self.binding(binding);
                    }
                }
            }
        }
        self.leaves(value);
    }

    fn binding(&self, binding: &mut Value) {
        let name = binding
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let Some(value) = binding.get("value") else {
            return;
        };
        let placeholder = match value.get("type").and_then(Value::as_str) {
            Some("secret") => value.get("id").and_then(Value::as_str).map(|id| {
                self.names_by_id
                    .get(id)
                    .map_or(id, String::as_str)
                    .to_owned()
            }),
            Some("plain") => value
                .get("value")
                .and_then(Value::as_str)
                .and_then(|text| self.plain_secret(&name, text)),
            _ => None,
        };
        if let Some(secret) = placeholder {
            binding["value"] = json!({ "$secret": secret });
        }
    }

    fn plain_secret(&self, binding_name: &str, text: &str) -> Option<String> {
        if let Some(found) = self.redactor.and_then(|r| marker_name(&r.redact(text))) {
            return Some(found);
        }
        let upper = binding_name.to_ascii_uppercase();
        (!text.is_empty() && SECRET_NAME_HINTS.iter().any(|hint| upper.contains(hint)))
            .then(|| binding_name.to_owned())
    }

    fn leaves(&self, value: &mut Value) {
        match value {
            Value::String(text) => {
                if let Some(redactor) = self.redactor
                    && let std::borrow::Cow::Owned(masked) = redactor.redact(text)
                {
                    *text = masked;
                }
            }
            Value::Array(items) => items.iter_mut().for_each(|item| self.leaves(item)),
            Value::Object(map) if !map.contains_key("$secret") => {
                map.values_mut().for_each(|item| self.leaves(item));
            }
            _ => {}
        }
    }
}

fn marker_name(text: &str) -> Option<String> {
    let start = text.find(MARK_PREFIX)? + MARK_PREFIX.len();
    let end = text[start..].find(MARK_SUFFIX)?;
    Some(text[start..start + end].to_owned())
}

/// The archive's placeholder rewriting, shared with template export.
#[derive(Debug, Clone, Copy, Default)]
pub struct ArchiveScrubber;

impl kas_app::PlaceholderScrubber for ArchiveScrubber {
    fn scrub(
        &self,
        file: &str,
        redactor: Option<&Redactor>,
        names_by_id: &BTreeMap<String, String>,
        value: &mut Value,
    ) {
        Scrub::new(redactor, names_by_id.clone()).apply(file, value);
    }
}
