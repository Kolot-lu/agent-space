//! Validation, role matching and serde round-trips for tooling types.

use super::{
    EnvBinding, EnvValue, McpServerConfig, McpServerInput, McpServerName, McpTransport, RoleFilter,
    Skill, SkillInput, SkillName, SkillSource, ToolSource,
};
use crate::{DomainError, McpServerId, ProjectId, RoleName, SecretId, SkillId};
use time::OffsetDateTime;
use uuid::Uuid;

fn project() -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(1))
}

fn role(name: &str) -> RoleName {
    RoleName::new(name).expect("role")
}

fn secret() -> SecretId {
    SecretId::from_uuid(Uuid::from_u128(9))
}

fn stdio(env: Vec<EnvBinding>) -> McpTransport {
    McpTransport::Stdio {
        command: "npx".into(),
        args: vec!["-y".into()],
        env,
    }
}

fn http(url: &str, headers: Vec<EnvBinding>) -> McpTransport {
    McpTransport::Http {
        url: url.into(),
        headers,
    }
}

fn server_input(transport: McpTransport) -> McpServerInput {
    McpServerInput::new(
        McpServerName::new("github").expect("name"),
        transport,
        RoleFilter::All,
    )
    .expect("input")
}

fn config(transport: McpTransport) -> McpServerConfig {
    McpServerConfig::new(
        McpServerId::from_uuid(Uuid::from_u128(2)),
        project(),
        server_input(transport),
        true,
        ToolSource::User,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("config")
}

fn skill_with(source: SkillSource) -> Skill {
    let input = SkillInput::new(
        SkillName::new("nsh").expect("name"),
        source,
        RoleFilter::Roles(vec![role("ui")]),
    )
    .expect("input");
    Skill::new(
        SkillId::from_uuid(Uuid::from_u128(3)),
        None,
        input,
        "Native shell".into(),
        true,
        "abc".into(),
    )
    .expect("skill")
}

#[test]
fn server_name_accepts_contract_charset() {
    assert!(McpServerName::new("a").is_ok());
    assert!(McpServerName::new("0shadcn_mcp-1").is_ok());
    assert!(McpServerName::new("a".repeat(40)).is_ok());
}

#[test]
fn server_name_rejects_bad_charset() {
    for bad in ["", "Github", "-x", "_x", "has space", &"a".repeat(41)] {
        assert!(matches!(
            McpServerName::new(bad),
            Err(DomainError::Invalid {
                field: "mcp_server_name",
                ..
            })
        ));
    }
}

#[test]
fn skill_name_uses_same_charset() {
    assert!(SkillName::new("nsh_skill").is_ok());
    assert!(SkillName::new("NSH").is_err());
}

#[test]
fn empty_stdio_command_is_rejected() {
    let err = McpTransport::Stdio {
        command: "  ".into(),
        args: vec![],
        env: vec![],
    }
    .validate()
    .unwrap_err();
    assert_eq!(
        err,
        DomainError::Invalid {
            field: "command",
            reason: "must not be empty",
        }
    );
}

#[test]
fn http_url_must_be_http_or_https() {
    assert!(http("https://mcp.example/mcp", vec![]).validate().is_ok());
    assert!(http("HTTP://localhost:9", vec![]).validate().is_ok());
    assert!(http("ftp://x", vec![]).validate().is_err());
    assert!(http("mcp.example", vec![]).validate().is_err());
}

#[test]
fn env_name_pattern_and_uniqueness() {
    assert!(EnvBinding::env("API_KEY", plain()).is_ok());
    assert!(EnvBinding::env("_TOKEN", plain()).is_ok());
    assert!(EnvBinding::env("api_key", plain()).is_err());
    assert!(EnvBinding::env("1KEY", plain()).is_err());
    assert!(EnvBinding::env("Authorization", plain()).is_err());
    assert!(EnvBinding::env("X-Api-Key", plain()).is_err());
    let dup = vec![
        EnvBinding::env("KEY", EnvValue::Plain { value: "a".into() }).expect("a"),
        EnvBinding::env("KEY", EnvValue::Plain { value: "b".into() }).expect("b"),
    ];
    assert!(stdio(dup).validate().is_err());
}

fn plain() -> EnvValue {
    EnvValue::Plain { value: "x".into() }
}

#[test]
fn header_names_accept_http_tokens() {
    assert!(EnvBinding::header("Authorization", plain()).is_ok());
    assert!(EnvBinding::header("X-Api-Key", plain()).is_ok());
    assert!(EnvBinding::header("X-Figma-Token", plain()).is_ok());
    assert!(
        http(
            "https://figma.example/mcp",
            vec![EnvBinding::header("Authorization", plain()).expect("h")]
        )
        .validate()
        .is_ok()
    );
}

#[test]
fn header_names_reject_empty_space_and_colon() {
    assert!(EnvBinding::header("", plain()).is_err());
    assert!(EnvBinding::header("X Api Key", plain()).is_err());
    assert!(EnvBinding::header("X-Api-Key:", plain()).is_err());
}

#[test]
fn header_duplicates_ignore_ascii_case() {
    let headers = vec![
        EnvBinding::header("authorization", plain()).expect("a"),
        EnvBinding::header("Authorization", plain()).expect("b"),
    ];
    let err = http("https://figma.example/mcp", headers)
        .validate()
        .unwrap_err();
    assert_eq!(
        err,
        DomainError::Invalid {
            field: "header",
            reason: "duplicate name",
        }
    );
}

#[test]
fn empty_roles_are_rejected() {
    assert!(RoleFilter::new(RoleFilter::Roles(vec![])).is_err());
    assert!(RoleFilter::new(RoleFilter::All).is_ok());
}

#[test]
fn role_filter_matches_all_or_listed() {
    let ui = role("ui");
    let core = role("core");
    assert!(RoleFilter::All.matches(&ui));
    let listed = RoleFilter::Roles(vec![ui.clone()]);
    assert!(listed.matches(&ui));
    assert!(!listed.matches(&core));
}

#[test]
fn role_filter_subset_table() {
    let ui = role("ui");
    let core = role("core");
    let only_ui = RoleFilter::Roles(vec![ui.clone()]);
    let ui_and_core = RoleFilter::Roles(vec![ui, core]);
    assert!(RoleFilter::All.is_subset_of(&RoleFilter::All));
    assert!(!RoleFilter::All.is_subset_of(&only_ui));
    assert!(only_ui.is_subset_of(&RoleFilter::All));
    assert!(only_ui.is_subset_of(&ui_and_core));
    assert!(!ui_and_core.is_subset_of(&only_ui));
    assert!(only_ui.is_subset_of(&only_ui));
}

#[test]
fn input_new_rejects_bad_transport() {
    let name = McpServerName::new("github").expect("name");
    assert!(McpServerInput::new(name, http("ftp://x", vec![]), RoleFilter::All).is_err());
}

#[test]
fn serde_round_trip_stdio_and_http_servers() {
    let stdio_cfg = config(stdio(vec![
        EnvBinding::env("TOKEN", EnvValue::Secret { id: secret() }).expect("env"),
    ]));
    let http_cfg = config(http(
        "https://figma.example/mcp",
        vec![
            EnvBinding::header(
                "X-Api-Key",
                EnvValue::Plain {
                    value: "flag".into(),
                },
            )
            .expect("h"),
        ],
    ));
    for cfg in [stdio_cfg, http_cfg] {
        let json = serde_json::to_string(&cfg).expect("ser");
        let back: McpServerConfig = serde_json::from_str(&json).expect("de");
        assert_eq!(back, cfg);
    }
}

#[test]
fn serde_round_trip_all_skill_sources() {
    let sources = [
        SkillSource::Folder {
            path: "/skills/nsh".into(),
        },
        SkillSource::Git {
            url: "https://git.example/nsh".into(),
            rev: Some("main".into()),
        },
        SkillSource::Repo {
            path: ".kas/skills/nsh".into(),
        },
    ];
    for source in sources {
        let skill = skill_with(source);
        let json = serde_json::to_string(&skill).expect("ser");
        let back: Skill = serde_json::from_str(&json).expect("de");
        assert_eq!(back, skill);
    }
}

#[test]
fn secret_env_serializes_id_without_value_field() {
    let binding = EnvBinding::env("TOKEN", EnvValue::Secret { id: secret() }).expect("env");
    let json = serde_json::to_value(&binding).expect("json");
    assert!(json.get("value").and_then(|v| v.get("value")).is_none());
    assert_eq!(
        json["value"]["id"].as_str(),
        Some(secret().to_string().as_str())
    );
}
