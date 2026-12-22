//! Wire-format tests: secret commands, outputs and the value redaction.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

const FAKE_VALUE: &str = "fake-wire-secret";

#[test]
fn list_and_scan_secret_command_shapes() {
    let list = ClientMessage::Request {
        id: RequestId(21),
        command: Command::ListSecrets {
            project: ProjectId::new("p1"),
            repo: Some(RepoId::new("r1")),
            env: Some("default".into()),
        },
    };
    assert_wire(
        &list,
        json!({
            "type": "request",
            "id": 21,
            "command": {
                "type": "list_secrets",
                "project": "p1",
                "repo": "r1",
                "env": "default"
            }
        }),
    );
    let scan = ClientMessage::Request {
        id: RequestId(22),
        command: Command::ScanEnvFiles {
            project: ProjectId::new("p1"),
        },
    };
    assert_wire(
        &scan,
        json!({
            "type": "request",
            "id": 22,
            "command": { "type": "scan_env_files", "project": "p1" }
        }),
    );
}

#[test]
fn create_secret_command_shape_and_debug_hides_value() {
    let command = Command::CreateSecret {
        project: ProjectId::new("p1"),
        name: "API_TOKEN".into(),
        description: "token".into(),
        scope: SecretScopeDto::Project,
        env: "default".into(),
        value: SensitiveString::new(FAKE_VALUE),
        roles: None,
    };
    let debug = format!("{command:?}");
    assert!(!debug.contains(FAKE_VALUE), "{debug}");
    let msg = ClientMessage::Request {
        id: RequestId(23),
        command,
    };
    assert_wire(
        &msg,
        json!({
            "type": "request",
            "id": 23,
            "command": {
                "type": "create_secret",
                "project": "p1",
                "name": "API_TOKEN",
                "description": "token",
                "scope": { "kind": "project" },
                "env": "default",
                "value": FAKE_VALUE
            }
        }),
    );
}

#[test]
fn update_delete_and_import_secret_command_shapes() {
    let update = ClientMessage::Request {
        id: RequestId(24),
        command: Command::UpdateSecret {
            secret: SecretId::new("s1"),
            description: Some("next".into()),
            value: Some(SensitiveString::new(FAKE_VALUE)),
        },
    };
    let debug = format!("{update:?}");
    assert!(!debug.contains(FAKE_VALUE), "{debug}");
    assert_wire(
        &update,
        json!({
            "type": "request",
            "id": 24,
            "command": {
                "type": "update_secret",
                "secret": "s1",
                "description": "next",
                "value": FAKE_VALUE
            }
        }),
    );
    let delete = ClientMessage::Request {
        id: RequestId(25),
        command: Command::DeleteSecret {
            secret: SecretId::new("s1"),
        },
    };
    assert_wire(
        &delete,
        json!({
            "type": "request",
            "id": 25,
            "command": { "type": "delete_secret", "secret": "s1" }
        }),
    );
    let import = ClientMessage::Request {
        id: RequestId(26),
        command: Command::ImportEnv {
            project: ProjectId::new("p1"),
            repo: RepoId::new("r1"),
            relative: ".env".into(),
            env: "default".into(),
            items: vec![EnvImportItemDto {
                name: "API_TOKEN".into(),
                description: "from env".into(),
            }],
            overwrite: false,
            delete_source: false,
        },
    };
    let encoded = serde_json::to_value(&import).unwrap();
    assert!(!encoded.to_string().contains("value"));
    assert_wire(
        &import,
        json!({
            "type": "request",
            "id": 26,
            "command": {
                "type": "import_env",
                "project": "p1",
                "repo": "r1",
                "relative": ".env",
                "env": "default",
                "items": [{ "name": "API_TOKEN", "description": "from env" }],
                "overwrite": false,
                "delete_source": false
            }
        }),
    );
}

#[test]
fn secret_output_dtos_never_carry_values() {
    let secret = sample_secret();
    let secrets = CommandOutput::Secrets {
        secrets: vec![secret.clone()],
    };
    let one = CommandOutput::Secret {
        secret: secret.clone(),
    };
    let findings = CommandOutput::EnvFindings {
        findings: vec![EnvFindingDto {
            repo: RepoId::new("r1"),
            relative: ".env".into(),
            env: "default".into(),
            tracked: false,
            example: false,
            keys: vec![EnvKeyDto {
                name: "API_TOKEN".into(),
                valid_name: true,
                imported: false,
            }],
            skipped_lines: 0,
        }],
    };
    let imported = CommandOutput::EnvImported {
        imported: vec!["API_TOKEN".into()],
        skipped_existing: Vec::new(),
        deleted_source: false,
    };
    for output in [&secrets, &one, &findings, &imported] {
        let json = serde_json::to_string(output).unwrap();
        assert!(!json.contains("value"), "{json}");
        assert!(!json.contains(FAKE_VALUE), "{json}");
    }
    assert_wire(
        &secrets,
        json!({
            "type": "secrets",
            "secrets": [sample_secret_json()]
        }),
    );
    assert_wire(
        &one,
        json!({
            "type": "secret",
            "secret": sample_secret_json()
        }),
    );
    assert_wire(
        &findings,
        json!({
            "type": "env_findings",
            "findings": [{
                "repo": "r1",
                "relative": ".env",
                "env": "default",
                "tracked": false,
                "example": false,
                "keys": [{ "name": "API_TOKEN", "valid_name": true, "imported": false }],
                "skipped_lines": 0
            }]
        }),
    );
    assert_wire(
        &imported,
        json!({
            "type": "env_imported",
            "imported": ["API_TOKEN"],
            "skipped_existing": [],
            "deleted_source": false
        }),
    );
}

fn sample_secret() -> SecretDto {
    SecretDto {
        id: SecretId::new("s1"),
        project: ProjectId::new("p1"),
        name: "API_TOKEN".into(),
        description: "token".into(),
        scope: SecretScopeDto::Repo {
            repo: RepoId::new("r1"),
        },
        env: "default".into(),
        roles: RoleFilterDto::All,
        created_at: UnixMillis(1),
        updated_at: UnixMillis(2),
        source: None,
    }
}

fn sample_secret_json() -> serde_json::Value {
    json!({
        "id": "s1",
        "project": "p1",
        "name": "API_TOKEN",
        "description": "token",
        "scope": { "kind": "repo", "repo": "r1" },
        "env": "default",
        "roles": { "type": "all" },
        "created_at": 1,
        "updated_at": 2
    })
}
