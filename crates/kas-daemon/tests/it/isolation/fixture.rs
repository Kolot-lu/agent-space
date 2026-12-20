//! Fake-agent script and placeholder agents for the isolation fixture.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::setup::Side;
use crate::common::write_script;
use kas_protocol::{Agent, ProjectId};
use std::path::PathBuf;

const PERMISSION_PROMPT: &str = "request-tool-permission";

pub(crate) fn blank_side() -> Side {
    Side {
        git: tempfile::tempdir().expect("git"),
        project: ProjectId::new("00000000-0000-0000-0000-000000000002"),
        root: String::new(),
        repo: String::new(),
        coord: dummy_agent(),
        worker: dummy_agent(),
        coord_token: String::new(),
        worker_token: String::new(),
    }
}

fn dummy_agent() -> Agent {
    serde_json::from_value(serde_json::json!({
        "id": "00000000-0000-0000-0000-000000000001",
        "project_id": "00000000-0000-0000-0000-000000000002",
        "name": "dummy",
        "role": "core",
        "kind": "worker",
        "model": {"provider": "fake", "model": "fake-model"},
        "permission_mode": "manual",
        "status": {"type": "idle"},
        "token_usage": {"input": 0, "output": 0, "cache_read": 0, "cache_write": 0},
    }))
    .expect("dummy agent")
}

pub(crate) fn write_isolation_script(data_dir: &std::path::Path) -> PathBuf {
    let path = data_dir.join("script.json");
    write_script(
        &path,
        &serde_json::json!({
            "session_id": "fake-iso",
            "turns": [
                {
                    "on_prompt_contains": "You coordinate coding agents",
                    "updates": [
                        {"type": "echo_mcp_token"},
                        {"type": "turn_finished", "stop_reason": "end_turn"},
                    ],
                },
                {
                    "on_prompt_contains": "echo-mcp-token",
                    "updates": [
                        {"type": "echo_mcp_token"},
                        {"type": "turn_finished", "stop_reason": "end_turn"},
                    ],
                },
                {
                    "on_prompt_contains": PERMISSION_PROMPT,
                    "permission": {
                        "tool_title": "Edit",
                        "description": "Write file",
                        "options": [
                            {"id": "allow", "label": "Allow", "kind": "allow_once"},
                            {"id": "reject", "label": "Reject", "kind": "reject_once"},
                        ],
                    },
                    "after_permission": [
                        {"type": "turn_finished", "stop_reason": "end_turn"},
                    ],
                },
            ],
        }),
    );
    path
}
