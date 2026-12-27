//! Parse `propose_settings_change` items from tagged JSON.

use kas_domain::ChangeKind;
use serde_json::Value;

const ITEM_CAP: usize = 200;

/// Parses `items[]` into domain [`ChangeKind`] values.
///
/// # Errors
/// Returns a one-line message for an unknown or removed kind, more than 200 items, or JSON
/// that does not match the domain serde shape (`type` tag).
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
    if kind == "import_secrets" {
        return Err(format!(
            "item {index}: import_secrets was removed; agents never read .env files, the user adds secrets on the Secrets screen"
        ));
    }
    if !known_kind(kind) {
        return Err(format!("item {index}: unknown change kind `{kind}`"));
    }
    let parsed: ChangeKind = serde_json::from_value(with_default_access(kind, value))
        .map_err(|err| format!("item {index}: invalid {kind}: {err}"))?;
    reject_copy_target(index, &parsed)?;
    reject_icon_path(index, &parsed)?;
    Ok(parsed)
}

/// `set_repo_access` with `access: "default"` resets the role's choice; the service fills
/// the access that results.
fn with_default_access(kind: &str, value: &Value) -> Value {
    let mut value = value.clone();
    if kind == "set_repo_access"
        && value.get("access").and_then(Value::as_str) == Some("default")
        && let Some(item) = value.as_object_mut()
    {
        item.insert("access".into(), "none".into());
        item.insert("reset".into(), true.into());
    }
    value
}

fn known_kind(kind: &str) -> bool {
    matches!(
        kind,
        "set_role_model"
            | "propose_rule"
            | "start_indexing"
            | "set_autonomy"
            | "set_secret_roles"
            | "copy_attachment"
            | "set_repo_roles"
            | "set_repo_access"
            | "set_primary_repo"
            | "set_project_icon"
    )
}

fn reject_copy_target(index: usize, kind: &ChangeKind) -> Result<(), String> {
    if !matches!(kind, ChangeKind::CopyAttachment { .. }) {
        return Ok(());
    }
    if kind.validate().is_ok() {
        Ok(())
    } else {
        Err(format!(
            "item {index}: CopyAttachment target must be relative to the repo"
        ))
    }
}

fn reject_icon_path(index: usize, kind: &ChangeKind) -> Result<(), String> {
    if !matches!(kind, ChangeKind::SetProjectIcon { .. }) {
        return Ok(());
    }
    kind.validate()
        .map_err(|err| format!("item {index}: SetProjectIcon {err}"))
}

#[cfg(test)]
mod tests {
    use super::parse_change_items;
    use kas_domain::ChangeKind;
    use serde_json::json;

    #[test]
    fn rejects_unknown_and_removed_kinds() {
        let unknown = parse_change_items(&[json!({"type": "wipe_disk"})]).expect_err("unknown");
        assert!(
            unknown.contains("unknown change kind `wipe_disk`"),
            "{unknown}"
        );
        let removed = parse_change_items(&[json!({
            "type": "import_secrets",
            "repo": "00000000-0000-0000-0000-000000000001",
            "relative": ".env",
            "env": "default",
            "items": [{"name": "API_TOKEN", "description": ""}],
            "delete_source": false
        })])
        .expect_err("removed");
        assert!(removed.contains("was removed"), "{removed}");
        let ok = parse_change_items(&[json!({"type": "start_indexing"})]).expect("ok");
        assert!(matches!(ok.as_slice(), [ChangeKind::StartIndexing]));
        let repo_roles = parse_change_items(&[json!({
            "type": "set_repo_roles",
            "repo": "00000000-0000-0000-0000-000000000007",
            "roles": ["core"]
        })])
        .expect("repo roles");
        assert!(matches!(
            repo_roles.as_slice(),
            [ChangeKind::SetRepoRoles { .. }]
        ));
        let access = parse_change_items(&[json!({
            "type": "set_repo_access",
            "repo": "00000000-0000-0000-0000-000000000007",
            "role": "ui",
            "access": "read"
        })])
        .expect("repo access");
        assert!(matches!(
            access.as_slice(),
            [ChangeKind::SetRepoAccess { .. }]
        ));
        let reset = parse_change_items(&[json!({
            "type": "set_repo_access",
            "repo": "00000000-0000-0000-0000-000000000007",
            "role": "ui",
            "access": "default"
        })])
        .expect("reset");
        assert!(matches!(
            reset.as_slice(),
            [ChangeKind::SetRepoAccess { reset: true, .. }]
        ));
        let icon = parse_change_items(&[json!({
            "type": "set_project_icon",
            "repo": "00000000-0000-0000-0000-000000000007",
            "relative": "assets/logo.png"
        })])
        .expect("icon");
        assert!(matches!(
            icon.as_slice(),
            [ChangeKind::SetProjectIcon { .. }]
        ));
        let svg = parse_change_items(&[json!({
            "type": "set_project_icon",
            "repo": "00000000-0000-0000-0000-000000000007",
            "relative": "assets/logo.svg"
        })])
        .expect_err("svg");
        assert!(svg.contains("png"), "{svg}");
        let primary = parse_change_items(&[json!({
            "type": "set_primary_repo",
            "repo": "00000000-0000-0000-0000-000000000007"
        })])
        .expect("primary");
        assert!(matches!(
            primary.as_slice(),
            [ChangeKind::SetPrimaryRepo { .. }]
        ));
    }

    #[test]
    fn parses_set_secret_roles() {
        let parsed = parse_change_items(&[json!({
            "type": "set_secret_roles",
            "secret": "00000000-0000-0000-0000-000000000009",
            "name": "API_TOKEN",
            "from": { "type": "all" },
            "roles": { "type": "roles", "roles": ["core"] }
        })])
        .expect("parse");
        assert!(matches!(
            parsed.as_slice(),
            [ChangeKind::SetSecretRoles { .. }]
        ));
    }

    #[test]
    fn parses_copy_attachment() {
        let parsed = parse_change_items(&[json!({
            "type": "copy_attachment",
            "attachment": "00000000-0000-0000-0000-000000000004",
            "name": "pack.zip",
            "repo": "00000000-0000-0000-0000-000000000007",
            "target": "design/assets",
            "overwrite": false
        })])
        .expect("parse");
        assert!(matches!(
            parsed.as_slice(),
            [ChangeKind::CopyAttachment {
                overwrite: false,
                ..
            }]
        ));
        let bad = parse_change_items(&[json!({
            "type": "copy_attachment",
            "attachment": "00000000-0000-0000-0000-000000000004",
            "name": "pack.zip",
            "repo": "00000000-0000-0000-0000-000000000007",
            "target": "../x",
            "overwrite": false
        })])
        .expect_err("parent");
        assert!(bad.contains("relative"), "{bad}");
    }
}
