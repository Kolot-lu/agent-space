//! Wire-format tests: secret-use listing and role updates.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

const FAKE_VALUE: &str = "fake-wire-secret";

#[test]
fn list_uses_and_set_roles_command_shapes() {
    let list = ClientMessage::Request {
        id: RequestId(27),
        command: Command::ListSecretUses {
            project: ProjectId::new("p1"),
            limit: 10,
            secret: None,
            agent: None,
        },
    };
    assert_wire(
        &list,
        json!({
            "type": "request",
            "id": 27,
            "command": { "type": "list_secret_uses", "project": "p1", "limit": 10 }
        }),
    );
    let set = ClientMessage::Request {
        id: RequestId(28),
        command: Command::SetSecretRoles {
            secret: SecretId::new("s1"),
            roles: RoleFilterDto::Roles {
                roles: vec!["core".into()],
            },
        },
    };
    assert_wire(
        &set,
        json!({
            "type": "request",
            "id": 28,
            "command": {
                "type": "set_secret_roles",
                "secret": "s1",
                "roles": { "type": "roles", "roles": ["core"] }
            }
        }),
    );
}

#[test]
fn secret_uses_output_never_carries_values() {
    let output = CommandOutput::SecretUses {
        uses: vec![SecretUseDto {
            secret: SecretId::new("s1"),
            secret_name: "API_TOKEN".into(),
            agent: Some(AgentId::new("a1")),
            agent_name: Some("worker".into()),
            command: Some("kas exec --secrets API_TOKEN -- true".into()),
            at: UnixMillis(3),
            task: None,
            outcome: SecretUseOutcomeDto::Injected,
        }],
    };
    let json = serde_json::to_string(&output).unwrap();
    assert!(!json.contains("value"), "{json}");
    assert!(!json.contains(FAKE_VALUE), "{json}");
    assert_wire(
        &output,
        json!({
            "type": "secret_uses",
            "uses": [{
                "secret": "s1",
                "secret_name": "API_TOKEN",
                "agent": "a1",
                "agent_name": "worker",
                "command": "kas exec --secrets API_TOKEN -- true",
                "at": 3,
                "outcome": "injected"
            }]
        }),
    );
}
