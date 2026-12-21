//! MCP-server change kinds map without secret values.

#![allow(clippy::expect_used)]

use super::kind::kind_out;
use kas_domain::{
    ChangeKind, EnvBinding, EnvValue, McpServerInput, McpServerName, McpTransport, RoleFilter,
    SecretId,
};
use kas_protocol::ChangeKindDto;
use uuid::Uuid;

use kas_domain::TaskId;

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
        ChangeKind::AddSkill {
            input: kas_domain::SkillInput::new(
                kas_domain::SkillName::new("nsh").expect("skill"),
                kas_domain::SkillSource::Folder {
                    path: "/skills/nsh".into(),
                },
                RoleFilter::All,
            )
            .expect("skill input"),
        },
        ChangeKind::RemoveSkill {
            name: kas_domain::SkillName::new("nsh").expect("skill"),
        },
        ChangeKind::SetSkillRoles {
            name: kas_domain::SkillName::new("nsh").expect("skill"),
            from: RoleFilter::All,
            roles: RoleFilter::All,
        },
        ChangeKind::AttachSkill {
            task: TaskId::from_uuid(Uuid::from_u128(8)),
            skill: kas_domain::SkillName::new("nsh").expect("skill"),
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
                | ChangeKindDto::AddSkill { .. }
                | ChangeKindDto::SetSkillRoles { .. }
                | ChangeKindDto::RemoveSkill { .. }
                | ChangeKindDto::AttachSkill { .. }
        ));
    }
}

#[test]
fn set_secret_roles_round_trips_protocol_and_domain() {
    let kind = ChangeKind::SetSecretRoles {
        secret: SecretId::from_uuid(Uuid::from_u128(9)),
        name: kas_domain::SecretName::new("API_TOKEN").expect("name"),
        from: RoleFilter::All,
        roles: RoleFilter::Roles(vec![kas_domain::RoleName::new("core").expect("role")]),
    };
    let dto = kind_out(&kind);
    let json = serde_json::to_string(&dto).expect("json");
    assert!(json.contains("set_secret_roles"), "{json}");
    assert!(!json.contains("s3cr3t"), "{json}");
    let back = super::kinds_in(vec![dto]).expect("in");
    assert_eq!(back, vec![kind]);
}

#[test]
fn copy_attachment_round_trips_protocol_and_domain() {
    let kind = ChangeKind::CopyAttachment {
        attachment: kas_domain::AttachmentId::from_uuid(Uuid::from_u128(4)),
        name: "pack.zip".into(),
        repo: kas_domain::RepoId::from_uuid(Uuid::from_u128(7)),
        target: "design/assets".into(),
        overwrite: true,
    };
    let dto = kind_out(&kind);
    let json = serde_json::to_string(&dto).expect("json");
    assert!(json.contains("copy_attachment"), "{json}");
    let back = super::kinds_in(vec![dto]).expect("in");
    assert_eq!(back, vec![kind]);
}
