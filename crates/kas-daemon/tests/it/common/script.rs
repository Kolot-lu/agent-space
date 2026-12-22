//! Fake-agent script builders for `kas-daemon` integration tests.

use std::path::Path;

pub(crate) const USER_TEXT: &str = "build the feature";
pub(crate) const CONTRACT_MARKER: &str = "contract-changed-marker";
pub(crate) const BUSY_PROMPT: &str = "frontend-busy-turn";
pub(crate) const PERMISSION_PROMPT: &str = "request-tool-permission";
pub(crate) const AFTER_PERMISSION: &str = "permission-granted-continue";

/// A turn asking for an `Edit` permission, then running `after` once it is answered.
pub(crate) fn permission_turn(after: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "on_prompt_contains": PERMISSION_PROMPT,
        "permission": {
            "tool_title": "Edit",
            "description": "Write file",
            "options": [
                {"id": "allow", "label": "Allow", "kind": "allow_once"},
                {"id": "reject", "label": "Reject", "kind": "reject_once"},
            ],
        },
        "after_permission": after,
    })
}

/// Writes a fake-agent script JSON value to `path`.
pub(crate) fn write_script(path: &Path, script: &serde_json::Value) {
    std::fs::write(path, script.to_string()).expect("write fake-agent script");
}

/// Empty fake-agent script under `data_dir/script.json` (no turns).
pub(crate) fn write_empty_fake_script(data_dir: &Path) -> std::path::PathBuf {
    let script = data_dir.join("script.json");
    write_script(
        &script,
        &serde_json::json!({"session_id":"fake","turns":[]}),
    );
    script
}

/// Two-update sequence that echoes `marker` as assistant text then finishes the turn.
pub(crate) fn ack_marker_updates(marker: &str) -> serde_json::Value {
    serde_json::json!([
        {"type": "assistant_text", "text": format!("ack {marker}")},
        {"type": "turn_finished", "stop_reason": "end_turn"},
    ])
}

/// Echoes the session MCP bearer token as assistant text, then ends the turn.
pub(crate) fn echo_mcp_token_updates() -> serde_json::Value {
    serde_json::json!([
        {"type": "echo_mcp_token"},
        {"type": "turn_finished", "stop_reason": "end_turn"},
    ])
}

/// Script for `SendToCoordinator`: bootstrap (with first user text) + worker token probe.
pub(crate) fn write_coordinator_mcp_script(path: &Path, user_marker: &str) {
    let script = serde_json::json!({
        "session_id": "fake-default",
        "turns": [
            {
                "on_prompt_contains": "You coordinate coding agents",
                "updates": [
                    {"type": "echo_mcp_token"},
                    {"type": "assistant_text", "text": format!("ack {user_marker}")},
                    {"type": "turn_finished", "stop_reason": "end_turn"},
                ],
            },
            {
                "on_prompt_contains": "echo-mcp-token",
                "updates": echo_mcp_token_updates(),
            },
        ],
    });
    write_script(path, &script);
}

/// Script for the composed-daemon coordinator loop scenario.
pub(crate) fn write_flow_script(path: &Path) {
    let script = serde_json::json!({
        "session_id": "fake-flow",
        "turns": [
            {
                "on_prompt_contains": "You coordinate coding agents",
                "updates": [
                    {"type": "echo_mcp_token"},
                    {"type": "assistant_text", "text": "planning work"},
                    {"type": "turn_finished", "stop_reason": "end_turn", "delay_ms": 50},
                ],
            },
            {
                "on_prompt_contains": "echo-mcp-token",
                "updates": echo_mcp_token_updates(),
            },
            {
                "on_prompt_contains": BUSY_PROMPT,
                "updates": [
                    {"type": "assistant_text", "text": "busy"},
                    {"type": "turn_finished", "stop_reason": "end_turn", "delay_ms": 800},
                ],
            },
            {
                "on_prompt_contains": CONTRACT_MARKER,
                "updates": ack_marker_updates(CONTRACT_MARKER),
            },
            permission_turn(&serde_json::json!([
                {"type": "assistant_text", "text": AFTER_PERMISSION},
                {"type": "turn_finished", "stop_reason": "end_turn"},
            ])),
        ],
    });
    write_script(path, &script);
}
