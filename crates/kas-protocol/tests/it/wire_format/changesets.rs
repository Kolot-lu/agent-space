//! Wire-format tests: one changeset DTO and one findings DTO.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn changeset_and_findings_wire_shapes() {
    let sheet = ChangesetDto {
        id: ChangesetId::new("c1"),
        project: ProjectId::new("p1"),
        author: ChangeAuthorDto::User,
        reason: "import keys".into(),
        created_at: UnixMillis(1),
        items: vec![ChangeItemDto {
            index: 0,
            kind: serde_json::from_value(json!({
                "type": "import_secrets",
                "repo": "r1",
                "relative": ".env",
                "env": "default",
                "items": [{ "name": "API_KEY", "description": "vault token" }],
                "delete_source": false
            }))
            .unwrap(),
            status: ItemStatusDto::Applied,
            error: None,
            has_undo: true,
        }],
    };
    assert_wire(
        &CommandOutput::Changeset {
            changeset: sheet.clone(),
        },
        json!({
            "type": "changeset",
            "changeset": sample_changeset_json()
        }),
    );
    assert_no_value_key(&serde_json::to_value(&sheet).expect("json"));

    let findings = OnboardingFindingsDto {
        id: ChangesetId::new("c1"),
        repos: vec![RepoOnboardingFindingsDto {
            repo: RepoId::new("r1"),
            stack: vec![OnboardingStackItemDto {
                kind: OnboardingStackKindDto::Rust,
                manifest: "Cargo.toml".into(),
                name: Some("app".into()),
            }],
            rule_files: vec![OnboardingRuleFileDto {
                path: "AGENTS.md".into(),
                format: Some(RuleFileFormat::AgentsMd),
            }],
            env_files: vec![OnboardingEnvFileDto {
                path: ".env".into(),
                env: "default".into(),
                example: false,
                keys: vec!["API_KEY".into()],
                empty_keys: vec!["EMPTY_KEY".into()],
                skipped_lines: 0,
                offered: false,
                skip_reason: Some(OnboardingEnvSkipReasonDto::AlreadyImported),
            }],
            plan_files: vec![OnboardingPlanFileDto {
                path: "ROADMAP.md".into(),
                score: 80,
                headings: 3,
                checkboxes: 2,
            }],
            icons: vec![OnboardingIconDto {
                path: "assets/logo.svg".into(),
                format: OnboardingIconFormatDto::Svg,
                usable: false,
            }],
            truncated: false,
        }],
    };
    assert_wire(
        &CommandOutput::OnboardingFindings {
            findings: findings.clone(),
        },
        json!({
            "type": "onboarding_findings",
            "findings": sample_findings_json()
        }),
    );
    assert_no_value_key(&serde_json::to_value(&findings).expect("json"));
}

fn sample_changeset_json() -> serde_json::Value {
    json!({
        "id": "c1",
        "project": "p1",
        "author": { "type": "user" },
        "reason": "import keys",
        "created_at": 1,
        "items": [{
            "index": 0,
            "kind": {
                "type": "import_secrets",
                "repo": "r1",
                "relative": ".env",
                "env": "default",
                "items": [{ "name": "API_KEY", "description": "vault token" }],
                "delete_source": false
            },
            "status": "applied",
            "error": null,
            "has_undo": true
        }]
    })
}

fn sample_findings_json() -> serde_json::Value {
    json!({
        "id": "c1",
        "repos": [{
            "repo": "r1",
            "stack": [{ "kind": "rust", "manifest": "Cargo.toml", "name": "app" }],
            "rule_files": [{ "path": "AGENTS.md", "format": "agents_md" }],
            "env_files": [{
                "path": ".env",
                "env": "default",
                "example": false,
                "keys": ["API_KEY"],
                "empty_keys": ["EMPTY_KEY"],
                "skipped_lines": 0,
                "offered": false,
                "skip_reason": "already_imported"
            }],
            "plan_files": [{
                "path": "ROADMAP.md",
                "score": 80,
                "headings": 3,
                "checkboxes": 2
            }],
            "icons": [{ "path": "assets/logo.svg", "format": "svg", "usable": false }],
            "truncated": false
        }]
    })
}

#[test]
fn onboarding_status_and_project_icon_wire_shapes() {
    assert_wire(
        &CommandOutput::OnboardingStatus {
            last: Some(OnboardingRunDto {
                changeset: ChangesetId::new("c1"),
                ran_at_ms: UnixMillis(5),
            }),
        },
        json!({
            "type": "onboarding_status",
            "last": { "changeset": "c1", "ran_at_ms": 5 }
        }),
    );
    let kind: ChangeKindDto = serde_json::from_value(json!({
        "type": "set_project_icon",
        "repo": "r1",
        "relative": "assets/logo.png"
    }))
    .expect("icon kind");
    assert!(matches!(kind, ChangeKindDto::SetProjectIcon { .. }));
}

#[test]
fn copy_attachment_wire_shape() {
    let kind: ChangeKindDto = serde_json::from_value(json!({
        "type": "copy_attachment",
        "attachment": "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
        "name": "pack.zip",
        "repo": "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
        "target": "design/assets",
        "overwrite": false
    }))
    .unwrap();
    assert_wire(
        &kind,
        json!({
            "type": "copy_attachment",
            "attachment": "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
            "name": "pack.zip",
            "repo": "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
            "target": "design/assets",
            "overwrite": false
        }),
    );
}

#[test]
fn repo_settings_view_wire_shape() {
    let view = RepoSettingsViewDto {
        id: RepoId::new("r1"),
        name: "backend".into(),
        path: "/tmp/backend".into(),
        roles: vec!["core".into()],
        primary: true,
        readers: vec!["docs".into()],
        denied: Vec::new(),
        remote: None,
    };
    assert_wire(
        &view,
        json!({
            "id": "r1",
            "name": "backend",
            "path": "/tmp/backend",
            "roles": ["core"],
            "primary": true,
            "readers": ["docs"]
        }),
    );
}

#[test]
fn set_secret_roles_wire_shape() {
    let kind: ChangeKindDto = serde_json::from_value(json!({
        "type": "set_secret_roles",
        "secret": "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
        "name": "API_TOKEN",
        "from": { "type": "all" },
        "roles": { "type": "roles", "roles": ["core"] }
    }))
    .unwrap();
    assert_wire(
        &kind,
        json!({
            "type": "set_secret_roles",
            "secret": "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
            "name": "API_TOKEN",
            "from": { "type": "all" },
            "roles": { "type": "roles", "roles": ["core"] }
        }),
    );
}

fn assert_no_value_key(root: &serde_json::Value) {
    let mut stack = vec![root];
    while let Some(value) = stack.pop() {
        match value {
            serde_json::Value::Object(map) => {
                assert!(
                    !map.contains_key("value"),
                    "DTO must not serialize a value field"
                );
                stack.extend(map.values());
            }
            serde_json::Value::Array(items) => stack.extend(items),
            _ => {}
        }
    }
}
