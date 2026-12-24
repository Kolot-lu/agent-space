//! Parse model catalogs from ACP `session/new` JSON / JSONL fixtures.

use super::types::ModelCatalogEntry;
use crate::jsonl::inbound_jsonl_msgs;
use kas_domain::{ModelId, ReasoningEffort};
use serde_json::Value;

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

/// Parses model entries from a recorded ACP JSONL transcript (`dir`/`msg` lines).
///
/// Uses the first inbound `session/new` **result** that yields at least one model.
#[must_use]
pub fn parse_models_from_acp_jsonl(text: &str) -> Vec<ModelCatalogEntry> {
    for msg in inbound_jsonl_msgs(text) {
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
        let mut entry = ModelCatalogEntry::new(id).with_reasoning_efforts(efforts);
        if let Some(name) = item.get("name").and_then(Value::as_str) {
            entry = entry.with_display_name(name);
        }
        out.push(entry);
    }
    if out.is_empty() { None } else { Some(out) }
}

fn parse_model_config_options(root: &Value) -> Vec<ModelCatalogEntry> {
    let Some(options) = root.get("configOptions").and_then(Value::as_array) else {
        return Vec::new();
    };
    let Some(choices) = select_choices(options, "model") else {
        return Vec::new();
    };
    let efforts = session_efforts(options);
    let mut out = Vec::with_capacity(choices.len());
    for choice in choices {
        let Some(id_str) = choice.get("value").and_then(Value::as_str) else {
            continue;
        };
        let Ok(id) = ModelId::new(id_str) else {
            continue;
        };
        let mut entry = ModelCatalogEntry::new(id).with_reasoning_efforts(efforts.clone());
        if let Some(name) = choice.get("name").and_then(Value::as_str) {
            entry = entry.with_display_name(name);
        }
        out.push(entry);
    }
    out
}

/// The `options` array of the select config option `config_id`, if present.
fn select_choices<'a>(options: &'a [Value], config_id: &str) -> Option<&'a Vec<Value>> {
    options
        .iter()
        .find(|config| config.get("id").and_then(Value::as_str) == Some(config_id))?
        .get("options")
        .and_then(Value::as_array)
}

/// Efforts from a session-wide `effort` select option (Claude); `default` means "unset".
fn session_efforts(options: &[Value]) -> Vec<ReasoningEffort> {
    let Some(choices) = select_choices(options, "effort") else {
        return Vec::new();
    };
    choices
        .iter()
        .filter_map(|choice| choice.get("value").and_then(Value::as_str))
        .filter(|value| *value != "default")
        .filter_map(|value| ReasoningEffort::new(value).ok())
        .collect()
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

#[cfg(test)]
pub(super) fn efforts_from_bracket_params_for_test(model_id: &str) -> Vec<ReasoningEffort> {
    efforts_from_bracket_params(model_id)
}
