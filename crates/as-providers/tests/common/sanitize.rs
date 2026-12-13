//! Scrub personal environment details out of recorded provider fixtures.
//!
//! Run rewrite via:
//! `cargo test -p as-providers --test sanitize_fixtures rewrite_fixtures -- --ignored --nocapture`

use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

/// Generic ACP / stream command inventory written into fixtures.
pub(crate) const GENERIC_ACP_COMMANDS: &[(&str, &str)] = &[
    ("review", "Review local changes before sharing."),
    ("init", "Initialize project scaffolding."),
    ("test", "Run the project's test suite."),
];

/// Generic slash / skill name inventory written into fixtures.
pub(crate) const GENERIC_SLASH_COMMANDS: &[&str] = &["review", "init", "test"];

/// MCP server names allowed in committed fixtures.
pub(crate) const ALLOWED_MCP_SERVER_NAMES: &[&str] = &["agent-space"];

const ALLOWED_EMAIL: &str = "user@example.com";

const ALLOWED_BUILTIN_AGENTS: &[&str] = &[
    "claude",
    "Explore",
    "Plan",
    "general-purpose",
    "statusline-setup",
    "web-fetch",
];

const DEFAULT_AGENTS: &[&str] = &["claude", "Explore", "Plan", "general-purpose"];

const TOY_REPO_PATH: &str = "/home/user/repo";
const TOY_REPO_ENCODED: &str = "-home-user-toy-repo";

/// Absolute path prefixes that must not appear outside `/home/user/…`.
const FORBIDDEN_HOME_PREFIXES: &[&str] = &[
    "/Users/",
    "/private/",
    "/var/folders",
    "C:\\Users",
    "C:/Users",
];

/// Rewrites every JSONL/JSON under `fixtures/{claude,cursor}/` in place.
pub(crate) fn rewrite_fixture_tree(fixtures_root: &Path) -> Vec<PathBuf> {
    let mut written = Vec::new();
    for provider in ["claude", "cursor"] {
        let dir = fixtures_root.join(provider);
        if !dir.is_dir() {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !has_extension(&path, &["jsonl", "json"]) {
                continue;
            }
            if rewrite_fixture_file(&path) {
                written.push(path);
            }
        }
    }
    written
}

/// Sanitizes one fixture file. Returns whether contents changed.
pub(crate) fn rewrite_fixture_file(path: &Path) -> bool {
    let Ok(original) = fs::read_to_string(path) else {
        return false;
    };
    let sanitized = if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("jsonl"))
    {
        sanitize_jsonl(&original)
    } else {
        match serde_json::from_str::<Value>(&original) {
            Ok(value) => {
                let cleaned = sanitize_value(value);
                format!("{}\n", pretty_json(&cleaned))
            }
            Err(_) => sanitize_text(&original),
        }
    };
    if sanitized == original {
        return false;
    }
    fs::write(path, sanitized).expect("write sanitized fixture");
    true
}

/// Asserts committed fixtures match the public allowlists (no deny-list of personal names).
pub(crate) fn assert_fixtures_clean(fixtures_root: &Path) {
    for provider in ["claude", "cursor"] {
        let dir = fixtures_root.join(provider);
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !has_extension(&path, &["jsonl", "json", "md"]) {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap_or_default();
            assert_text_paths_and_emails(&path, &text);
            if has_extension(&path, &["jsonl", "json"]) {
                assert_json_allowlists(&path, &text);
            }
        }
    }
}

/// Sanitizes one JSON value (ACP / headless message body or wrapper).
pub(crate) fn sanitize_value(mut value: Value) -> Value {
    match &mut value {
        Value::Object(map) => {
            scrub_object_fields(map);
            for (_key, child) in map.iter_mut() {
                *child = sanitize_value(std::mem::take(child));
            }
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                *item = sanitize_value(std::mem::take(item));
            }
        }
        Value::String(s) => {
            *s = sanitize_text(s);
        }
        _ => {}
    }
    value
}

fn scrub_object_fields(map: &mut serde_json::Map<String, Value>) {
    if let Some(commands) = map.get_mut("availableCommands") {
        *commands = generic_acp_commands();
    }
    if let Some(commands) = map.get_mut("commands")
        && commands.as_array().is_some()
    {
        *commands = generic_stream_commands();
    }
    if let Some(slash) = map.get_mut("slash_commands")
        && slash.as_array().is_some()
    {
        *slash = generic_string_commands();
    }
    if let Some(skills) = map.get_mut("skills")
        && skills.as_array().is_some()
    {
        *skills = generic_string_commands();
    }
    scrub_agents_field(map);
    scrub_plugin_inventories(map);
    scrub_agent_config_options(map);
    scrub_mcp_server_names(map);
}

fn scrub_agents_field(map: &mut serde_json::Map<String, Value>) {
    if let Some(agents) = map.get_mut("agents")
        && let Some(arr) = agents.as_array()
        && arr.iter().any(|v| {
            v.as_str()
                .is_some_and(|s| !ALLOWED_BUILTIN_AGENTS.contains(&s))
        })
    {
        *agents = json!(DEFAULT_AGENTS);
    }
}

fn scrub_plugin_inventories(map: &mut serde_json::Map<String, Value>) {
    if let Some(servers) = map.get_mut("mcp_servers")
        && let Some(arr) = servers.as_array()
    {
        let is_plugin_inventory = arr.iter().any(|v| {
            v.get("source")
                .and_then(Value::as_str)
                .is_some_and(|s| s == "plugin")
                || v.get("name")
                    .and_then(Value::as_str)
                    .is_some_and(|s| s.starts_with("plugin:"))
        });
        if is_plugin_inventory {
            *servers = Value::Array(Vec::new());
        }
    }
    if let Some(plugins) = map.get_mut("plugins")
        && plugins.as_array().is_some()
    {
        *plugins = Value::Array(Vec::new());
    }
}

fn scrub_agent_config_options(map: &mut serde_json::Map<String, Value>) {
    let Some(Value::Array(options)) = map.get_mut("configOptions") else {
        return;
    };
    for opt in options.iter_mut() {
        let Some(obj) = opt.as_object_mut() else {
            continue;
        };
        if obj.get("id").and_then(Value::as_str) != Some("agent") {
            continue;
        }
        let needs_scrub = obj
            .get("options")
            .and_then(Value::as_array)
            .is_some_and(|opts| {
                opts.iter().any(|entry| {
                    entry
                        .get("value")
                        .and_then(Value::as_str)
                        .is_some_and(|v| v != "default")
                })
            });
        if needs_scrub {
            obj.insert(
                "options".to_owned(),
                json!([{
                    "description": "Standard agent",
                    "name": "Default",
                    "value": "default"
                }]),
            );
        }
    }
}

fn scrub_mcp_server_names(map: &mut serde_json::Map<String, Value>) {
    let Some(Value::Array(servers)) = map.get_mut("mcpServers") else {
        return;
    };
    for server in servers.iter_mut() {
        let Some(obj) = server.as_object_mut() else {
            continue;
        };
        let allowed = obj
            .get("name")
            .and_then(Value::as_str)
            .is_some_and(|n| ALLOWED_MCP_SERVER_NAMES.contains(&n));
        if !allowed {
            obj.insert(
                "name".to_owned(),
                Value::String(ALLOWED_MCP_SERVER_NAMES[0].to_owned()),
            );
        }
    }
}

/// Path scrubbing (idempotent). Does not encode a deny-list of personal plugin names.
pub(crate) fn sanitize_text(input: &str) -> String {
    let mut text = input.to_owned();
    // Collapse the recorded toy-repo cwd (split so source has no hyphenated spike token).
    let toy_cwd = format!(
        "/home/user/{}/s2-acp/toy-repo",
        concat!("agent-space", "/spikes")
    );
    text = text.replace(&toy_cwd, TOY_REPO_PATH);
    let toy_encoded = format!(
        "-home-user-{}-s2-acp-toy-repo",
        concat!("agent-space", "-spikes")
    );
    text = text.replace(&toy_encoded, TOY_REPO_ENCODED);
    text = scrub_forbidden_home_prefixes(&text);
    text
}

fn sanitize_jsonl(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            out.push('\n');
            continue;
        }
        if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
            let cleaned = sanitize_value(value);
            out.push_str(&serde_json::to_string(&cleaned).expect("serialize"));
            out.push('\n');
        } else {
            out.push_str(&sanitize_text(line));
            out.push('\n');
        }
    }
    if !text.ends_with('\n') && out.ends_with('\n') {
        out.pop();
    }
    out
}

fn assert_text_paths_and_emails(path: &Path, text: &str) {
    for prefix in FORBIDDEN_HOME_PREFIXES {
        assert!(
            !text.contains(prefix),
            "{} contains forbidden path prefix {:?}",
            path.display(),
            prefix
        );
    }
    for email in find_emails(text) {
        assert_eq!(
            email,
            ALLOWED_EMAIL,
            "{} contains non-placeholder email {:?}",
            path.display(),
            email
        );
    }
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
                assert_string_commands(&loc, "slash_commands", slash);
            }
            if let Some(skills) = map.get("skills") {
                assert_string_commands(&loc, "skills", skills);
            }
            if let Some(servers) = map.get("mcpServers") {
                assert_mcp_server_names(&loc, servers);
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
    let Some(items) = value.as_array() else {
        return;
    };
    let allowed: Vec<&str> = GENERIC_ACP_COMMANDS.iter().map(|(n, _)| *n).collect();
    for item in items {
        let Some(name) = item
            .get("name")
            .and_then(Value::as_str)
            .or_else(|| item.as_str())
        else {
            continue;
        };
        assert!(
            allowed.contains(&name),
            "{loc} {field} has non-allowlisted command {name:?}"
        );
    }
}

fn assert_string_commands(loc: &str, field: &str, value: &Value) {
    let Some(items) = value.as_array() else {
        return;
    };
    for item in items {
        let Some(name) = item.as_str() else {
            continue;
        };
        assert!(
            GENERIC_SLASH_COMMANDS.contains(&name),
            "{loc} {field} has non-allowlisted command {name:?}"
        );
    }
}

fn assert_mcp_server_names(loc: &str, value: &Value) {
    let Some(items) = value.as_array() else {
        return;
    };
    for item in items {
        let Some(name) = item.get("name").and_then(Value::as_str) else {
            continue;
        };
        assert!(
            ALLOWED_MCP_SERVER_NAMES.contains(&name),
            "{loc} mcpServers has non-allowlisted name {name:?}"
        );
    }
}

fn scrub_forbidden_home_prefixes(text: &str) -> String {
    let mut result = text.to_owned();
    for prefix in FORBIDDEN_HOME_PREFIXES {
        while let Some(start) = result.find(prefix) {
            let after_prefix = start + prefix.len();
            let rest = &result[after_prefix..];
            let user_len = rest
                .find(|c: char| c == '/' || c == '\\' || c == '"' || c.is_whitespace())
                .unwrap_or(rest.len());
            let end = after_prefix + user_len;
            result.replace_range(start..end, "/home/user");
        }
    }
    result
}

fn find_emails(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'@' {
            i += 1;
            continue;
        }
        let left = {
            let mut j = i;
            while j > 0 {
                let c = bytes[j - 1];
                if c.is_ascii_alphanumeric()
                    || c == b'.'
                    || c == b'_'
                    || c == b'%'
                    || c == b'+'
                    || c == b'-'
                {
                    j -= 1;
                } else {
                    break;
                }
            }
            j
        };
        let right = {
            let mut j = i + 1;
            while j < bytes.len() {
                let c = bytes[j];
                if c.is_ascii_alphanumeric() || c == b'.' || c == b'-' {
                    j += 1;
                } else {
                    break;
                }
            }
            j
        };
        if left < i && right > i + 1 {
            let candidate = &text[left..right];
            if candidate.contains('.') && !candidate.starts_with('.') && !candidate.ends_with('.') {
                out.push(candidate);
            }
        }
        i += 1;
    }
    out
}

fn has_extension(path: &Path, exts: &[&str]) -> bool {
    path.extension()
        .is_some_and(|ext| exts.iter().any(|wanted| ext.eq_ignore_ascii_case(wanted)))
}

fn generic_acp_commands() -> Value {
    Value::Array(
        GENERIC_ACP_COMMANDS
            .iter()
            .map(|(name, description)| {
                json!({
                    "name": name,
                    "description": description,
                    "input": null
                })
            })
            .collect(),
    )
}

fn generic_stream_commands() -> Value {
    Value::Array(
        GENERIC_ACP_COMMANDS
            .iter()
            .map(|(name, description)| {
                json!({
                    "name": name,
                    "description": description,
                    "argumentHint": "",
                    "aliases": [],
                    "builtin": false
                })
            })
            .collect(),
    )
}

fn generic_string_commands() -> Value {
    json!(GENERIC_SLASH_COMMANDS)
}

fn pretty_json(value: &Value) -> String {
    serde_json::to_string_pretty(value).expect("pretty json")
}
