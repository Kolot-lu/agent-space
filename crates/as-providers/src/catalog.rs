//! Model catalogs per provider: static fallbacks, fixture discovery, in-memory cache.
//!
//! Live CLI discovery is out of scope here; tests and callers feed **recorded** ACP
//! `session/new` payloads (JSON or JSONL). Persistence belongs to Settings/store later.

use as_domain::{ModelId, ProviderId, ReasoningEffort};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

/// Where a catalog came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalogSource {
    /// Built-in list on the provider profile.
    Fallback,
    /// Parsed from recorded / discovered CLI or ACP output.
    Discovered,
}

/// One selectable model in a provider catalog.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ModelCatalogEntry {
    /// Model id as used for ACP `session/set_config_option` / spawn (`ModelChoice.model`).
    id: ModelId,
    /// Optional reasoning-effort values supported for this model (empty when unused).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    reasoning_efforts: Vec<ReasoningEffort>,
}

impl ModelCatalogEntry {
    /// Builds an entry with no reasoning efforts.
    #[must_use]
    pub fn new(id: ModelId) -> Self {
        Self {
            id,
            reasoning_efforts: Vec::new(),
        }
    }

    /// Builds an entry with optional reasoning efforts.
    #[must_use]
    pub fn with_reasoning_efforts(mut self, efforts: Vec<ReasoningEffort>) -> Self {
        self.reasoning_efforts = efforts;
        self
    }

    /// Model identifier.
    #[must_use]
    pub fn id(&self) -> &ModelId {
        &self.id
    }

    /// Reasoning efforts advertised for this model (may be empty).
    #[must_use]
    pub fn reasoning_efforts(&self) -> &[ReasoningEffort] {
        &self.reasoning_efforts
    }
}

/// Catalog of models for one provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelCatalog {
    provider: ProviderId,
    models: Vec<ModelCatalogEntry>,
    source: CatalogSource,
}

impl ModelCatalog {
    /// Builds a fallback catalog from profile data.
    #[must_use]
    pub fn fallback(provider: ProviderId, models: Vec<ModelCatalogEntry>) -> Self {
        Self {
            provider,
            models,
            source: CatalogSource::Fallback,
        }
    }

    /// Builds a discovered catalog (from fixtures / future CLI parse).
    #[must_use]
    pub fn discovered(provider: ProviderId, models: Vec<ModelCatalogEntry>) -> Self {
        Self {
            provider,
            models,
            source: CatalogSource::Discovered,
        }
    }

    /// Provider this catalog belongs to.
    #[must_use]
    pub fn provider(&self) -> &ProviderId {
        &self.provider
    }

    /// Entries in catalog order.
    #[must_use]
    pub fn models(&self) -> &[ModelCatalogEntry] {
        &self.models
    }

    /// Whether this list is the static fallback or discovered data.
    #[must_use]
    pub fn source(&self) -> CatalogSource {
        self.source
    }
}

/// In-memory catalog cache keyed by provider (persistence comes later).
#[derive(Debug, Clone, Default)]
pub struct ModelCatalogCache {
    by_provider: HashMap<ProviderId, ModelCatalog>,
}

impl ModelCatalogCache {
    /// Empty cache.
    #[must_use]
    pub fn new() -> Self {
        Self {
            by_provider: HashMap::new(),
        }
    }

    /// Returns a cached catalog when present.
    #[must_use]
    pub fn get(&self, provider: &ProviderId) -> Option<&ModelCatalog> {
        self.by_provider.get(provider)
    }

    /// Inserts or replaces a catalog for a provider.
    pub fn insert(&mut self, catalog: ModelCatalog) {
        self.by_provider
            .insert(catalog.provider().clone(), catalog);
    }

    /// Removes a cached catalog.
    pub fn remove(&mut self, provider: &ProviderId) -> Option<ModelCatalog> {
        self.by_provider.remove(provider)
    }

    /// Clears all cached catalogs.
    pub fn clear(&mut self) {
        self.by_provider.clear();
    }
}

/// Parses model entries from an ACP `session/new` result object (or a fixture wrapping it).
///
/// Prefers `models.availableModels` (Cursor). Falls back to `configOptions` with `id=model`
/// (Claude). Invalid ids are skipped.
#[must_use]
pub fn parse_models_from_session_new(value: &Value) -> Vec<ModelCatalogEntry> {
    let root = session_new_root(value);
    if let Some(entries) = parse_available_models(root) {
        return entries;
    }
    parse_model_config_options(root)
}

/// Parses model entries from a spike-style ACP JSONL recording (`dir`/`msg` lines).
///
/// Uses the first inbound `session/new` **result** that yields at least one model.
#[must_use]
pub fn parse_models_from_acp_jsonl(text: &str) -> Vec<ModelCatalogEntry> {
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if row.get("dir").and_then(Value::as_str) != Some("in") {
            continue;
        }
        let Some(msg) = row.get("msg") else {
            continue;
        };
        let Some(result) = msg.get("result") else {
            continue;
        };
        let entries = parse_models_from_session_new(result);
        if !entries.is_empty() {
            return entries;
        }
    }
    Vec::new()
}

fn session_new_root(value: &Value) -> &Value {
    if value.get("models").is_some() || value.get("configOptions").is_some() {
        return value;
    }
    if let Some(result) = value.get("result")
        && (result.get("models").is_some() || result.get("configOptions").is_some())
    {
        return result;
    }
    value
}

fn parse_available_models(root: &Value) -> Option<Vec<ModelCatalogEntry>> {
    let models = root.get("models")?.get("availableModels")?.as_array()?;
    let mut out = Vec::with_capacity(models.len());
    for item in models {
        let id_str = item
            .get("modelId")
            .and_then(Value::as_str)
            .or_else(|| item.get("id").and_then(Value::as_str))?;
        let Ok(id) = ModelId::new(id_str) else {
            continue;
        };
        let efforts = efforts_from_bracket_params(id_str);
        out.push(ModelCatalogEntry::new(id).with_reasoning_efforts(efforts));
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn parse_model_config_options(root: &Value) -> Vec<ModelCatalogEntry> {
    let Some(options) = root.get("configOptions").and_then(Value::as_array) else {
        return Vec::new();
    };
    for config in options {
        if config.get("id").and_then(Value::as_str) != Some("model") {
            continue;
        }
        let Some(choices) = config.get("options").and_then(Value::as_array) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(choices.len());
        for choice in choices {
            let Some(id_str) = choice.get("value").and_then(Value::as_str) else {
                continue;
            };
            let Ok(id) = ModelId::new(id_str) else {
                continue;
            };
            out.push(ModelCatalogEntry::new(id));
        }
        return out;
    }
    Vec::new()
}

/// Pulls effort-like values from Cursor-style `name[k=v,...]` model ids.
fn efforts_from_bracket_params(model_id: &str) -> Vec<ReasoningEffort> {
    let Some(start) = model_id.find('[') else {
        return Vec::new();
    };
    let Some(end) = model_id.rfind(']') else {
        return Vec::new();
    };
    if end <= start + 1 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for part in model_id[start + 1..end].split(',') {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        if !matches!(key, "reasoning_effort" | "effort" | "reasoning") {
            continue;
        }
        if let Ok(effort) = ReasoningEffort::new(value)
            && !out.iter().any(|existing| existing == &effort)
        {
            out.push(effort);
        }
    }
    out
}

/// Stable summary for snapshots: provider, source, model ids and efforts as strings.
#[must_use]
pub fn catalog_snapshot(catalog: &ModelCatalog) -> Value {
    serde_json::json!({
        "provider": catalog.provider().as_str(),
        "source": catalog.source(),
        "models": catalog.models().iter().map(|entry| {
            serde_json::json!({
                "id": entry.id().as_str(),
                "reasoning_efforts": entry
                    .reasoning_efforts()
                    .iter()
                    .map(ReasoningEffort::as_str)
                    .collect::<Vec<_>>(),
            })
        }).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(rel: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(rel)
    }

    #[test]
    fn parses_claude_model_catalog_fixture() {
        let text = std::fs::read_to_string(fixture("claude/model-catalog.json")).expect("read");
        let value: Value = serde_json::from_str(&text).expect("json");
        let models = parse_models_from_session_new(&value);
        assert!(models.iter().any(|m| m.id().as_str() == "haiku"));
        assert!(models.iter().any(|m| m.id().as_str() == "opus"));
        insta::assert_json_snapshot!(
            "claude_discovered_models",
            catalog_snapshot(&ModelCatalog::discovered(
                ProviderId::new("claude").expect("id"),
                models,
            ))
        );
    }

    #[test]
    fn parses_cursor_model_catalog_fixture() {
        let text = std::fs::read_to_string(fixture("cursor/model-catalog.json")).expect("read");
        let value: Value = serde_json::from_str(&text).expect("json");
        let models = parse_models_from_session_new(&value);
        assert!(models.iter().any(|m| m.id().as_str() == "default[]"));
        assert!(
            models
                .iter()
                .any(|m| m.id().as_str().starts_with("composer-2.5"))
        );
        let with_effort = models
            .iter()
            .find(|m| m.id().as_str().contains("reasoning_effort="))
            .expect("effort model");
        assert_ne!(with_effort.reasoning_efforts(), &[]);
        insta::assert_json_snapshot!(
            "cursor_discovered_models",
            catalog_snapshot(&ModelCatalog::discovered(
                ProviderId::new("cursor").expect("id"),
                models,
            ))
        );
    }

    #[test]
    fn extracts_bracket_efforts() {
        let efforts = efforts_from_bracket_params(
            "grok-4.7[context=256k,reasoning_effort=high,fast=true]",
        );
        assert_eq!(
            efforts,
            vec![ReasoningEffort::new("high").expect("effort")]
        );
        assert_eq!(
            efforts_from_bracket_params("default[]"),
            Vec::<ReasoningEffort>::new()
        );
    }
}
