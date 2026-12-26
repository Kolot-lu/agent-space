//! Flattens a tool's input JSON schema into parameter rows.

use serde_json::{Map, Value};

/// One row of a tool's parameter table.
pub(super) struct Param {
    pub(super) name: String,
    pub(super) ty: String,
    pub(super) required: bool,
    pub(super) description: String,
}

/// Parameter rows for an input schema: top-level properties, plus one level of `a.b` rows.
pub(super) fn params(schema: &Map<String, Value>) -> Vec<Param> {
    let root = Value::Object(schema.clone());
    let mut rows = Vec::new();
    collect(&root, &root, "", true, &mut rows);
    rows
}

fn collect(node: &Value, root: &Value, prefix: &str, descend: bool, out: &mut Vec<Param>) {
    let node = resolve(node, root);
    let required = required_names(&node);
    let Some(props) = node.get("properties").and_then(Value::as_object) else {
        return;
    };
    // Sort by name: `serde_json` keeps declaration order only when a workspace crate enables
    // `preserve_order`, so the map order alone would make the doc depend on the build.
    let mut props: Vec<(&String, &Value)> = props.iter().collect();
    props.sort_by(|a, b| a.0.cmp(b.0));
    for (name, prop) in props {
        let resolved = resolve(prop, root);
        let mut ty = type_label(&resolved);
        let mut description = description_of(prop, &resolved);
        if let Some(values) = enum_values(&resolved) {
            let list = values.join("`, `");
            let sep = if description.is_empty() { "" } else { " " };
            description = format!("{description}{sep}One of: `{list}`.");
        }
        let is_object = resolved.get("properties").is_some();
        if is_object && !descend {
            ty = "object".to_string();
        }
        out.push(Param {
            name: format!("{prefix}{name}"),
            ty,
            required: required.contains(&name.as_str()),
            description,
        });
        if is_object && descend {
            collect(&resolved, root, &format!("{prefix}{name}."), false, out);
        }
    }
}

fn required_names(node: &Value) -> Vec<&str> {
    node.get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// Follows `$ref`, and unwraps `anyOf`/`oneOf` of "T or null" (and single-variant) forms.
fn resolve(node: &Value, root: &Value) -> Value {
    if let Some(target) = node.get("$ref").and_then(Value::as_str) {
        let path = target.trim_start_matches('#');
        if let Some(found) = root.pointer(path) {
            return resolve(found, root);
        }
    }
    for key in ["anyOf", "oneOf"] {
        let Some(variants) = node.get(key).and_then(Value::as_array) else {
            continue;
        };
        let non_null: Vec<&Value> = variants.iter().filter(|v| !is_null_type(v)).collect();
        if let [only] = non_null.as_slice() {
            return resolve(only, root);
        }
    }
    node.clone()
}

fn is_null_type(v: &Value) -> bool {
    v.get("type").and_then(Value::as_str) == Some("null")
}

fn description_of(original: &Value, resolved: &Value) -> String {
    let own = original.get("description").and_then(Value::as_str);
    let inner = resolved.get("description").and_then(Value::as_str);
    own.or(inner)
        .into_iter()
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
}

fn enum_values(node: &Value) -> Option<Vec<String>> {
    if let Some(list) = node.get("enum").and_then(Value::as_array) {
        return Some(list.iter().filter_map(value_text).collect());
    }
    let variants = node.get("oneOf").and_then(Value::as_array)?;
    let values: Vec<String> = variants
        .iter()
        .filter_map(|v| v.get("const").and_then(value_text))
        .collect();
    (!values.is_empty() && values.len() == variants.len()).then_some(values)
}

fn value_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Null => None,
        other => Some(other.to_string()),
    }
}

fn type_label(node: &Value) -> String {
    if enum_values(node).is_some() {
        return "enum".to_string();
    }
    match node.get("type") {
        Some(Value::String(t)) => single_type(t, node),
        Some(Value::Array(list)) => {
            let names: Vec<String> = list
                .iter()
                .filter_map(Value::as_str)
                .filter(|t| *t != "null")
                .map(|t| single_type(t, node))
                .collect();
            if names.is_empty() {
                "any".to_string()
            } else {
                names.join(" \\| ")
            }
        }
        _ if node.get("anyOf").is_some() || node.get("oneOf").is_some() => "variant".to_string(),
        _ => "any".to_string(),
    }
}

fn single_type(t: &str, node: &Value) -> String {
    if t != "array" {
        return t.to_string();
    }
    let item = node
        .get("items")
        .and_then(|i| i.get("type"))
        .and_then(Value::as_str);
    item.map_or_else(|| "array".to_string(), |i| format!("array of {i}"))
}
