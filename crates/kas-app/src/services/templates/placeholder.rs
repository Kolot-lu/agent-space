//! Secret placeholders and path checks shared by the template format and its planner.

use crate::{AppError, AppResult};
use kas_domain::McpServerInput;
use serde_json::Value;
use std::collections::BTreeSet;

/// Parses a stored server value into its input, replacing each `{"$secret": NAME}` by
/// `lookup(NAME)` (a vault secret reference). A placeholder without a secret is dropped
/// together with its binding: the server is added without that variable and the name is
/// reported as missing, never invented.
///
/// # Errors
/// [`AppError::Validation`] when the value is not a valid server.
pub(super) fn server_input(
    value: &Value,
    lookup: impl Fn(&str) -> Option<Value>,
) -> AppResult<McpServerInput> {
    let mut value = value.clone();
    for list in ["env", "headers"] {
        let Some(Value::Array(bindings)) = value.pointer_mut(&format!("/transport/{list}")) else {
            continue;
        };
        bindings.retain_mut(|binding| {
            let Some(name) = binding
                .pointer("/value/$secret")
                .and_then(Value::as_str)
                .map(str::to_owned)
            else {
                return true;
            };
            lookup(&name).is_some_and(|found| {
                binding["value"] = found;
                true
            })
        });
    }
    serde_json::from_value(value).map_err(|err| invalid(format!("Invalid MCP server: {err}")))
}

/// Names used by `{"$secret": NAME}` placeholders in `value`, sorted.
pub(super) fn placeholder_names(value: &Value) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    collect(value, &mut names);
    names
}

fn collect(value: &Value, names: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            if let (1, Some(Value::String(name))) = (map.len(), map.get("$secret")) {
                names.insert(name.clone());
            } else {
                map.values().for_each(|item| collect(item, names));
            }
        }
        Value::Array(items) => items.iter().for_each(|item| collect(item, names)),
        _ => {}
    }
}

/// True for a non-empty relative path made of plain components (no `..`, no root).
pub(super) fn safe_relative(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains(':')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

fn invalid(message: String) -> AppError {
    AppError::Validation(message)
}
