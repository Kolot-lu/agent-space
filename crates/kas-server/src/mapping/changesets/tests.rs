//! MCP-server change kinds map without secret values.

#![allow(clippy::expect_used)]

use super::kind::kind_out;
use kas_domain::{
    ChangeKind, EnvBinding, EnvValue, McpServerInput, McpServerName, McpTransport, RoleFilter,
    SecretId,
};
use kas_protocol::ChangeKindDto;
use uuid::Uuid;

const LEAK: &str = "super-secret-mcp-value-xx";

#[test]
fn mcp_kinds_map_without_values() {
    let secret = SecretId::from_uuid(Uuid::from_u128(3));
    let headers = [
        EnvBinding::header("Authorization", EnvValue::Secret { id: secret }).expect("header"),
        EnvBinding::header(
            "X-Trace",
            EnvValue::Plain {
                value: LEAK.to_owned(),
            },
        )
        .expect("plain"),
    ];
    let input = McpServerInput::new(
        McpServerName::new("figma").expect("name"),
        McpTransport::Http {
            url: "https://mcp.figma.com/mcp".into(),
            headers: headers.into(),
        },
        RoleFilter::All,
    )
    .expect("input");
    let kinds = [
        ChangeKind::AddMcpServer { input },
        ChangeKind::SetMcpServerEnabled {
            name: McpServerName::new("figma").expect("name"),
            enabled: false,
        },
        ChangeKind::SetMcpServerRoles {
            name: McpServerName::new("figma").expect("name"),
            from: RoleFilter::All,
            roles: RoleFilter::All,
        },
        ChangeKind::RemoveMcpServer {
            name: McpServerName::new("figma").expect("name"),
        },
    ];
    for kind in kinds {
        let dto = kind_out(&kind);
        let json = serde_json::to_string(&dto).expect("json");
        assert!(!json.contains(LEAK), "{json}");
        assert!(matches!(
            dto,
            ChangeKindDto::AddMcpServer { .. }
                | ChangeKindDto::SetMcpServerEnabled { .. }
                | ChangeKindDto::SetMcpServerRoles { .. }
                | ChangeKindDto::RemoveMcpServer { .. }
        ));
    }
}
