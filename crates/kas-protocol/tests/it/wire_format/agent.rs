//! Agent workspace wire fields.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn worktree_workspace_round_trips_repo_and_others() {
    let workspace = AgentWorkspace::Worktree {
        cwd: "/wt/backend".into(),
        repo: "repo-backend".into(),
        others: vec![RepoCheckout {
            repo: "repo-frontend".into(),
            path: "/wt/frontend".into(),
        }],
        read_only: Vec::new(),
    };
    assert_wire(
        &workspace,
        json!({
            "kind": "worktree",
            "cwd": "/wt/backend",
            "repo": "repo-backend",
            "others": [{ "repo": "repo-frontend", "path": "/wt/frontend" }]
        }),
    );
}

#[test]
fn worktree_workspace_without_new_fields_still_loads() {
    let loaded: AgentWorkspace = serde_json::from_value(json!({
        "kind": "worktree",
        "cwd": "/wt"
    }))
    .unwrap();
    assert_eq!(
        loaded,
        AgentWorkspace::Worktree {
            cwd: "/wt".into(),
            repo: String::new(),
            others: Vec::new(),
            read_only: Vec::new(),
        }
    );
}

#[test]
fn set_agent_model_command_round_trips() {
    assert_wire(
        &Command::SetAgentModel {
            agent: AgentId::new("a1"),
            model: "opus".into(),
            reasoning_effort: Some("high".into()),
        },
        json!({
            "type": "set_agent_model",
            "agent": "a1",
            "model": "opus",
            "reasoning_effort": "high"
        }),
    );
    assert_wire(
        &Command::SetAgentModel {
            agent: AgentId::new("a1"),
            model: "opus".into(),
            reasoning_effort: None,
        },
        json!({ "type": "set_agent_model", "agent": "a1", "model": "opus" }),
    );
}

#[test]
fn context_usage_event_and_option_round_trip() {
    assert_wire(
        &AgentEventKind::ContextUsage {
            used_tokens: 144_000,
            window_tokens: 400_000,
        },
        json!({ "type": "context_usage", "used_tokens": 144_000, "window_tokens": 400_000 }),
    );
    let option = ModelOption {
        id: "opus".into(),
        display_name: None,
        reasoning_efforts: Vec::new(),
        context_window: Some(200_000),
    };
    assert_wire(
        &option,
        json!({ "id": "opus", "reasoning_efforts": [], "context_window": 200_000 }),
    );
}
