//! Parse `propose_settings_change` items from tagged JSON.

use kas_domain::ChangeKind;
use serde_json::Value;
use std::path::Path;

const ITEM_CAP: usize = 200;

/// Parses `items[]` into domain [`ChangeKind`] values.
///
/// # Errors
/// Returns a one-line message for an unknown kind, more than 200 items, an absolute
/// `ImportSecrets` path, or JSON that does not match the domain serde shape (`type` tag).
pub(crate) fn parse_change_items(items: &[Value]) -> Result<Vec<ChangeKind>, String> {
    if items.len() > ITEM_CAP {
        return Err(format!("at most {ITEM_CAP} items, got {}", items.len()));
    }
    items
        .iter()
        .enumerate()
        .map(|(index, value)| parse_one(index, value))
        .collect()
}

fn parse_one(index: usize, value: &Value) -> Result<ChangeKind, String> {
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("item {index}: missing type"))?;
    if !known_kind(kind) {
        return Err(format!("item {index}: unknown change kind `{kind}`"));
    }
    let parsed: ChangeKind = serde_json::from_value(value.clone())
        .map_err(|err| format!("item {index}: invalid {kind}: {err}"))?;
    reject_absolute_import(index, &parsed)?;
    Ok(parsed)
}

fn known_kind(kind: &str) -> bool {
    matches!(
        kind,
        "set_role_model" | "propose_rule" | "start_indexing" | "import_secrets" | "set_autonomy"
    )
}

fn reject_absolute_import(index: usize, kind: &ChangeKind) -> Result<(), String> {
    let ChangeKind::ImportSecrets { relative, .. } = kind else {
        return Ok(());
    };
    if Path::new(relative).is_absolute() {
        return Err(format!(
            "item {index}: ImportSecrets path must be relative to the repo"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::parse_change_items;
    use kas_domain::ChangeKind;
    use serde_json::json;

    #[test]
    fn rejects_unknown_kind_and_absolute_secret_path() {
        let unknown = parse_change_items(&[json!({"type": "wipe_disk"})]).expect_err("unknown");
        assert!(
            unknown.contains("unknown change kind `wipe_disk`"),
            "{unknown}"
        );
        let absolute = parse_change_items(&[json!({
            "type": "import_secrets",
            "repo": "00000000-0000-0000-0000-000000000001",
            "relative": "/tmp/.env",
            "env": "default",
            "items": [{"name": "API_TOKEN", "description": ""}],
            "delete_source": false
        })])
        .expect_err("absolute");
        assert!(absolute.contains("relative"), "{absolute}");
        let ok = parse_change_items(&[json!({"type": "start_indexing"})]).expect("ok");
        assert!(matches!(ok.as_slice(), [ChangeKind::StartIndexing]));
    }
}
