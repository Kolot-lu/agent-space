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
