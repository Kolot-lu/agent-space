//! Fixture sanitizer entrypoints and hygiene guards.
//!
//! Rewrite committed recordings:
//! `cargo test -p as-providers --test sanitize_fixtures rewrite_fixtures -- --ignored --nocapture`

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use common::sanitize::{
    assert_fixtures_clean, rewrite_fixture_tree, sanitize_text, sanitize_value,
};
use serde_json::json;
use std::path::PathBuf;

fn fixtures_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

#[test]
fn fixtures_contain_no_personal_environment() {
    assert_fixtures_clean(&fixtures_root());
}

#[test]
#[ignore = "rewrites fixtures in place; run explicitly after recording new sessions"]
fn rewrite_fixtures() {
    let written = rewrite_fixture_tree(&fixtures_root());
    eprintln!("sanitized {} fixture file(s)", written.len());
    for path in &written {
        eprintln!("  {}", path.display());
    }
    assert_fixtures_clean(&fixtures_root());
}

#[test]
fn sanitize_replaces_available_commands_and_mcp_name() {
    let raw = json!({
        "msg": {
            "params": {
                "update": {
                    "sessionUpdate": "available_commands_update",
                    "availableCommands": [
                        {"name": "some-plugin", "description": "local plugin helper", "input": null},
                        {"name": "other-tool", "description": "another local tool", "input": null}
                    ]
                }
            },
            "result": {
                "mcpServers": [{
                    "name": "local-demo-server",
                    "type": "http",
                    "url": "http://127.0.0.1:8790/mcp"
                }],
                "configOptions": [{
                    "id": "agent",
                    "options": [
                        {"name": "Default", "value": "default"},
                        {"name": "custom-agent", "value": "custom-agent"}
                    ]
                }]
            }
        }
    });
    let cleaned = sanitize_value(raw);
    let cmds = &cleaned["msg"]["params"]["update"]["availableCommands"];
    assert_eq!(cmds.as_array().map(Vec::len), Some(3));
    assert_eq!(cmds[0]["name"], "review");
    assert_eq!(
        cleaned["msg"]["result"]["mcpServers"][0]["name"],
        "agent-space"
    );
    let agents = &cleaned["msg"]["result"]["configOptions"][0]["options"];
    assert_eq!(agents.as_array().map(Vec::len), Some(1));
    assert_eq!(agents[0]["value"], "default");
}

#[test]
fn sanitize_rewrites_host_home_paths() {
    let cleaned = sanitize_text("/Users/someone/Projects/demo and C:\\Users\\someone\\demo");
    assert!(!cleaned.contains("/Users/"));
    assert!(!cleaned.contains("C:\\Users"));
    assert!(cleaned.contains("/home/user"));
}
