//! Wire-format tests: events.

#![allow(clippy::unwrap_used)]

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn event_agent_status_shape() {
    let agent = Agent {
        id: AgentId::new("a1"),
        project_id: ProjectId::new("p1"),
        name: "worker".into(),
        role: "core".into(),
        kind: AgentKind::Worker,
        model: ModelChoice {
            provider: "claude".into(),
            model: "opus".into(),
            reasoning_effort: None,
        },
        permission_mode: PermissionMode::Manual,
        status: AgentStatus::WaitingLimit {
            provider: "claude".into(),
            resets_at: None,
        },
        session_id: None,
        workspace: None,
        token_usage: TokenUsage::default(),
        removed_at: None,
        context_usage: None,
    };
    let msg = ServerMessage::Event {
        event: Event::AgentSaved { agent },
    };
    assert_wire(
        &msg,
        json!({
            "type": "event",
            "event": {
                "type": "agent_saved",
                "agent": {
                    "id": "a1",
                    "project_id": "p1",
                    "name": "worker",
                    "role": "core",
                    "kind": "worker",
                    "model": {
                        "provider": "claude",
                        "model": "opus"
                    },
                    "permission_mode": "manual",
                    "status": {
                        "type": "waiting_limit",
                        "provider": "claude"
                    },
                    "token_usage": {
                        "input": 0,
                        "output": 0,
                        "cache_read": 0,
                        "cache_write": 0
                    }
                }
            }
        }),
    );
}

#[test]
fn ids_and_times_are_plain_json() {
    let id = ProjectId::new("019a1234-5678-7abc-8def-0123456789ab");
    assert_eq!(
        serde_json::to_value(&id).unwrap(),
        json!("019a1234-5678-7abc-8def-0123456789ab")
    );
    let at = UnixMillis(1_700_000_000_000);
    assert_eq!(
        serde_json::to_value(at).unwrap(),
        json!(1_700_000_000_000_i64)
    );
}

#[test]
fn rules_changed_event_shape() {
    let msg = ServerMessage::Event {
        event: Event::RulesChanged {
            project_id: ProjectId::new("p1"),
        },
    };
    assert_wire(
        &msg,
        json!({
            "type": "event",
            "event": {
                "type": "rules_changed",
                "project_id": "p1"
            }
        }),
    );
}

#[test]
fn project_includes_repos() {
    let project = Project {
        id: ProjectId::new("p1"),
        name: "Demo".into(),
        created_at: UnixMillis(1_700_000_000_000),
        root: "/tmp/demo".into(),
        description: None,
        icon: ProjectIcon::Monogram,
        isolation: IsolationMode::InPlace,
        coordinator_can_edit_identity: true,
        repos: vec![ProjectRepo {
            id: RepoId::new("r1"),
            name: "main".into(),
            path: "/tmp/demo".into(),
            default_branch: "main".into(),
            roles: vec!["core".into()],
            primary: true,
            readers: Vec::new(),
            denied: Vec::new(),
            remote: Some("https://example.test/demo.git".into()),
            merge_checks: Vec::new(),
        }],
        storage_path: None,
        moved: None,
    };
    assert_wire(
        &project,
        json!({
            "id": "p1",
            "name": "Demo",
            "created_at": 1_700_000_000_000_i64,
            "root": "/tmp/demo",
            "icon": { "kind": "monogram" },
            "isolation": "in_place",
            "coordinator_can_edit_identity": true,
            "repos": [{
                "id": "r1",
                "name": "main",
                "path": "/tmp/demo",
                "default_branch": "main",
                "roles": ["core"],
                "primary": true,
                "remote": "https://example.test/demo.git",
                "merge_checks": []
            }]
        }),
    );
}

#[test]
fn secret_used_event_shape() {
    let msg = ServerMessage::Event {
        event: Event::SecretUsed {
            project: ProjectId::new("p1"),
        },
    };
    let json = serde_json::to_string(&msg).unwrap();
    assert!(!json.contains("value"), "{json}");
    assert_wire(
        &msg,
        json!({
            "type": "event",
            "event": { "type": "secret_used", "project": "p1" }
        }),
    );
}

#[test]
fn event_resync_shape_and_default() {
    let msg = ServerMessage::Event {
        event: Event::Resync { missed: 7 },
    };
    assert_wire(
        &msg,
        json!({"type": "event", "event": {"type": "resync", "missed": 7}}),
    );
    // A sender that gives no count still tells the client to read again.
    let bare: ServerMessage =
        serde_json::from_value(json!({"type": "event", "event": {"type": "resync"}})).unwrap();
    assert_eq!(
        bare,
        ServerMessage::Event {
            event: Event::Resync { missed: 0 }
        }
    );
}
