//! Wire-format tests: secret commands, outputs and the value redaction.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

const FAKE_VALUE: &str = "fake-wire-secret";

#[test]
fn list_secrets_command_shape() {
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
fn update_and_delete_secret_command_shapes() {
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
    for output in [&secrets, &one] {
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
