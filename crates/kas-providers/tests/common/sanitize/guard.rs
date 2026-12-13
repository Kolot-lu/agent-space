//! Allowlist checks on committed fixtures (no personal-name deny-list).

use super::commands::{ALLOWED_MCP_SERVER_NAMES, GENERIC_ACP_COMMANDS, GENERIC_SLASH_COMMANDS};
use super::paths::assert_text_paths_and_emails;
use super::{has_extension, visit_provider_fixtures};
use serde_json::Value;
use std::fs;
use std::path::Path;

/// Asserts committed fixtures match the public allowlists.
pub(crate) fn assert_fixtures_clean(fixtures_root: &Path) {
    visit_provider_fixtures(fixtures_root, &["jsonl", "json", "md"], |path| {
        let text = fs::read_to_string(&path).unwrap_or_default();
        assert_text_paths_and_emails(&path, &text);
        if has_extension(&path, &["jsonl", "json"]) {
            assert_json_allowlists(&path, &text);
        }
    });
}

fn assert_json_allowlists(path: &Path, text: &str) {
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("jsonl"))
    {
        for (line_no, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
                assert_value_allowlists(path, line_no + 1, &value);
            }
        }
        return;
    }
    if let Ok(value) = serde_json::from_str::<Value>(text) {
        assert_value_allowlists(path, 0, &value);
    }
}

fn assert_value_allowlists(path: &Path, line_no: usize, value: &Value) {
    let loc = if line_no == 0 {
        path.display().to_string()
    } else {
        format!("{}:{}", path.display(), line_no)
    };
    match value {
        Value::Object(map) => {
            if let Some(commands) = map.get("availableCommands") {
                assert_command_objects(&loc, "availableCommands", commands);
            }
            if let Some(commands) = map.get("commands") {
                assert_command_objects(&loc, "commands", commands);
            }
            if let Some(slash) = map.get("slash_commands") {
                assert_names_in_allowlist(
                    &loc,
                    "slash_commands",
                    slash,
                    GENERIC_SLASH_COMMANDS,
                    Value::as_str,
                );
            }
            if let Some(skills) = map.get("skills") {
                assert_names_in_allowlist(
                    &loc,
                    "skills",
                    skills,
                    GENERIC_SLASH_COMMANDS,
                    Value::as_str,
                );
            }
            if let Some(servers) = map.get("mcpServers") {
                assert_names_in_allowlist(
                    &loc,
                    "mcpServers",
                    servers,
                    ALLOWED_MCP_SERVER_NAMES,
                    |item| item.get("name").and_then(Value::as_str),
                );
            }
            for child in map.values() {
                assert_value_allowlists(path, line_no, child);
            }
        }
        Value::Array(items) => {
            for item in items {
                assert_value_allowlists(path, line_no, item);
            }
        }
        _ => {}
    }
}

fn assert_command_objects(loc: &str, field: &str, value: &Value) {
    let allowed: Vec<&str> = GENERIC_ACP_COMMANDS.iter().map(|(n, _)| *n).collect();
    assert_names_in_allowlist(loc, field, value, &allowed, |item| {
        item.get("name")
            .and_then(Value::as_str)
            .or_else(|| item.as_str())
    });
}

fn assert_names_in_allowlist(
    loc: &str,
    field: &str,
    value: &Value,
    allowed: &[&str],
    name_of: impl Fn(&Value) -> Option<&str>,
) {
    let Some(items) = value.as_array() else {
        return;
    };
    for item in items {
        let Some(name) = name_of(item) else {
            continue;
        };
        assert!(
            allowed.contains(&name),
            "{loc} {field} has non-allowlisted name {name:?}"
        );
    }
}
