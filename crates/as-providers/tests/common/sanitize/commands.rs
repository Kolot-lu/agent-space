//! Command / MCP / agent inventories written into sanitized fixtures.

use serde_json::{Map, Value, json};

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

const ALLOWED_BUILTIN_AGENTS: &[&str] = &[
    "claude",
    "Explore",
    "Plan",
    "general-purpose",
    "statusline-setup",
    "web-fetch",
];

const DEFAULT_AGENTS: &[&str] = &["claude", "Explore", "Plan", "general-purpose"];

/// Replaces command / agent / MCP fields on one JSON object with allowlisted values.
pub(crate) fn scrub_object_fields(map: &mut Map<String, Value>) {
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

fn scrub_agents_field(map: &mut Map<String, Value>) {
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

fn scrub_plugin_inventories(map: &mut Map<String, Value>) {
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

fn scrub_agent_config_options(map: &mut Map<String, Value>) {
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

fn scrub_mcp_server_names(map: &mut Map<String, Value>) {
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
