//! Builds a [`Command`] value for any variant name by letting serde say what is missing.
//!
//! serde does not report which field an error belongs to, so every correction is tried on each
//! node of the draft and kept only when the error message changes.

use kas_protocol::Command;
use serde_json::{Value, json};
use std::collections::{HashSet, VecDeque};

type Path = Vec<String>;

/// Starting fields for variants whose payload serde cannot describe (untagged enums).
const HINTS: &[(&str, &str, &str)] = &[("CleanupStorage", "request", "all_free")];

fn fallbacks(error: &str) -> Vec<Value> {
    let mut values = vec![json!(""), json!(0), json!(false), json!([]), json!({})];
    if let Some(variant) = expected_variant(error) {
        values.insert(0, json!(variant));
    }
    values
}

/// First backticked name after "expected" in a serde "unknown variant" message.
fn expected_variant(message: &str) -> Option<String> {
    if !message.contains("variant") {
        return None;
    }
    let rest = message.split(", expected ").nth(1)?;
    let start = rest.find('`')? + 1;
    Some(rest[start..start + rest[start..].find('`')?].to_owned())
}

fn paths(value: &Value, here: &mut Path, out: &mut Vec<Path>) {
    out.push(here.clone());
    if let Value::Object(map) = value {
        for (key, child) in map {
            here.push(key.clone());
            paths(child, here, out);
            here.pop();
        }
    }
}

fn node_mut<'a>(root: &'a mut Value, path: &Path) -> Option<&'a mut Value> {
    let mut node = root;
    for key in path {
        node = node.get_mut(key.as_str())?;
    }
    Some(node)
}

/// `ListProjects` → `list_projects` (serde `snake_case` for the `type` tag).
fn type_tag(variant: &str) -> String {
    let mut out = String::new();
    for (index, ch) in variant.chars().enumerate() {
        if ch.is_ascii_uppercase() && index > 0 {
            out.push('_');
        }
        out.push(ch.to_ascii_lowercase());
    }
    out
}

fn attempt(draft: &Value) -> Result<Command, String> {
    serde_json::from_value::<Command>(draft.clone()).map_err(|err| err.to_string())
}

/// Whether serde's `error` talks about a value like `value`.
fn mentioned(value: &Value, error: &str) -> bool {
    match value {
        Value::String(text) => {
            error.contains(&format!("string \"{text}\""))
                || error.contains(&format!("variant `{text}`"))
        }
        Value::Number(number) => error.contains(&format!("integer `{number}`")),
        Value::Bool(flag) => error.contains(&format!("boolean `{flag}`")),
        Value::Array(_) => error.contains("sequence"),
        Value::Object(_) => error.contains("map"),
        Value::Null => error.contains("null") || error.contains("unit"),
    }
}

/// Every draft one correction away from `draft` that touches a node `error` talks about.
fn neighbors(draft: &Value, error: &str) -> Vec<Value> {
    let mut all = Vec::new();
    paths(draft, &mut Vec::new(), &mut all);
    let missing = error
        .strip_prefix("missing field `")
        .and_then(|rest| rest.split('`').next());
    let mut out = Vec::new();
    for path in &all {
        let mut copy = draft.clone();
        let Some(node) = node_mut(&mut copy, path) else {
            continue;
        };
        let trials: Vec<Value> = match (missing, &*node) {
            (Some(field), Value::Object(map)) => {
                let mut grown = map.clone();
                grown.insert(field.to_owned(), json!(""));
                vec![Value::Object(grown)]
            }
            (None, _)
                if !path.is_empty() && path != &["type".to_owned()] && mentioned(node, error) =>
            {
                fallbacks(error)
            }
            _ => Vec::new(),
        };
        for trial in trials {
            let mut next = draft.clone();
            if let Some(slot) = node_mut(&mut next, path) {
                *slot = trial;
            }
            if attempt(&next).as_ref().err().is_none_or(|now| now != error) {
                out.push(next);
            }
        }
    }
    out
}

/// Returns a valid [`Command`] for `variant`.
///
/// # Panics
/// Panics when no draft within the search budget parses.
pub(crate) fn sample(variant: &str) -> Command {
    let mut start = json!({ "type": type_tag(variant) });
    for (name, field, value) in HINTS {
        if *name == variant {
            start[*field] = json!(value);
        }
    }
    let mut seen = HashSet::from([start.to_string()]);
    let mut queue = VecDeque::from([start]);
    let mut last_error = String::new();
    for _ in 0..20_000 {
        let Some(draft) = queue.pop_front() else {
            break;
        };
        match attempt(&draft) {
            Ok(command) => return command,
            Err(error) => {
                for next in neighbors(&draft, &error) {
                    if seen.insert(next.to_string()) {
                        queue.push_back(next);
                    }
                }
                last_error = error;
            }
        }
    }
    panic!("could not build a sample for {variant}: {last_error}");
}
