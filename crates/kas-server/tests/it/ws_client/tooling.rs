//! `/ui` MCP-server catalog, list, mutate, and redaction.

use super::*;
use kas_protocol::{
    Command, CommandOutput, McpBindingWriteDto, McpServerWriteDto, McpTransportWriteDto, Outcome,
    RequestId, RoleFilterDto, SensitiveString,
};

const SEEDED: &str = "fake-mcp-github-token-value";

#[tokio::test]
async fn mcp_catalog_add_and_list_omit_secret_values() {
    let (mut ws, harness, git, agent) = connect_with_idle_agent("mcp-crud").await;
    let project = agent.project_id.clone();
    harness.memory_fakes.files.set_content(
        ".mcp.json",
        r#"{"mcpServers":{"from-repo":{"command":"npx","args":["-y","repo-mcp"]}}}"#,
    );
    assert_catalog(&mut ws).await;
    add_github(&mut ws, project.clone()).await;
    assert_listed(&mut ws, project).await;
    let _ = git;
}

#[tokio::test]
async fn github_missing_secret_keeps_the_catalog_env_name() {
    let (mut ws, _harness, git, agent) = connect_with_idle_agent("mcp-missing").await;
    let project = agent.project_id.clone();
    add_github(&mut ws, project.clone()).await;
    delete_github_secret(&mut ws, project.clone()).await;
    send_request(&mut ws, RequestId(320), Command::ListMcpServers { project }).await;
    let Outcome::Success {
        output: CommandOutput::McpServers { servers },
    } = expect_success(&mut ws, RequestId(320)).await
    else {
        panic!("expected McpServers");
    };
    let github = servers
        .iter()
        .find(|row| row.name == "github")
        .expect("github");
    assert!(github.missing_secret);
    assert_eq!(
        github.missing_secret_name.as_deref(),
        Some("GITHUB_PERSONAL_ACCESS_TOKEN")
    );
    let _ = git;
}

#[tokio::test]
async fn mcp_enable_roles_and_remove_round_trip() {
    let (mut ws, _harness, git, agent) = connect_with_idle_agent("mcp-mutate").await;
    let project = agent.project_id.clone();
    add_github(&mut ws, project.clone()).await;
    disable_github(&mut ws, project.clone()).await;
    update_github_roles(&mut ws, project.clone()).await;
    remove_github(&mut ws, project).await;
    let _ = git;
}

pub(crate) async fn add_github(
    ws: &mut kas_server::testing::WsStream,
    project: kas_protocol::ProjectId,
) {
    send_request(
        ws,
        RequestId(301),
        Command::AddMcpServer {
            project,
            input: github_input(),
        },
    )
    .await;
    let added = expect_success(ws, RequestId(301)).await;
    assert_no_seeded(&added);
    let server = server_out(added);
    assert_eq!(server.name, "github");
    assert!(server.enabled);
}

async fn assert_catalog(ws: &mut kas_server::testing::WsStream) {
    send_request(ws, RequestId(300), Command::ListMcpCatalog).await;
    let Outcome::Success {
        output: CommandOutput::McpCatalog { entries },
    } = expect_success(ws, RequestId(300)).await
    else {
        panic!("expected McpCatalog");
    };
    assert!(entries.iter().any(|entry| entry.id == "github"));
    assert!(entries.iter().any(|entry| {
        entry
            .required_env
            .iter()
            .any(|name| name == "GITHUB_PERSONAL_ACCESS_TOKEN")
    }));
}

async fn assert_listed(ws: &mut kas_server::testing::WsStream, project: kas_protocol::ProjectId) {
    send_request(ws, RequestId(302), Command::ListMcpServers { project }).await;
    let listed = expect_success(ws, RequestId(302)).await;
    assert_no_seeded(&listed);
    let Outcome::Success {
        output: CommandOutput::McpServers { servers },
    } = listed
    else {
        panic!("expected McpServers");
    };
    assert!(servers.iter().any(|row| row.name == "github"));
    assert!(servers.iter().any(|row| {
        row.name == "from-repo"
            && matches!(row.source, kas_protocol::McpServerSourceDto::Repo { .. })
    }));
}

async fn disable_github(ws: &mut kas_server::testing::WsStream, project: kas_protocol::ProjectId) {
    send_request(
        ws,
        RequestId(303),
        Command::SetMcpServerEnabled {
            project,
            id: "github".into(),
            enabled: false,
        },
    )
    .await;
    assert!(!server_out(expect_success(ws, RequestId(303)).await).enabled);
}

async fn update_github_roles(
    ws: &mut kas_server::testing::WsStream,
    project: kas_protocol::ProjectId,
) {
    send_request(
        ws,
        RequestId(304),
        Command::UpdateMcpServer {
            project,
            id: "github".into(),
            input: McpServerWriteDto {
                name: "github".into(),
                transport: github_input().transport,
                roles: RoleFilterDto::Roles {
                    roles: vec!["backend".into()],
                },
            },
        },
    )
    .await;
    let updated = server_out(expect_success(ws, RequestId(304)).await);
    assert_eq!(
        updated.roles,
        RoleFilterDto::Roles {
            roles: vec!["backend".into()]
        }
    );
    assert_no_seeded_server(&updated);
}

async fn remove_github(ws: &mut kas_server::testing::WsStream, project: kas_protocol::ProjectId) {
    send_request(
        ws,
        RequestId(307),
        Command::RemoveMcpServer {
            project,
            id: "github".into(),
        },
    )
    .await;
    assert!(matches!(
        expect_success(ws, RequestId(307)).await,
        Outcome::Success {
            output: CommandOutput::Done
        }
    ));
}

fn github_input() -> McpServerWriteDto {
    McpServerWriteDto {
        name: "github".into(),
        transport: McpTransportWriteDto::Stdio {
            command: "npx".into(),
            args: vec!["-y".into(), "@modelcontextprotocol/server-github".into()],
            env: vec![McpBindingWriteDto {
                name: "GITHUB_PERSONAL_ACCESS_TOKEN".into(),
                value: Some(SensitiveString::new(SEEDED)),
                secret: None,
            }],
        },
        roles: RoleFilterDto::All,
    }
}

fn server_out(outcome: Outcome) -> kas_protocol::McpServerViewDto {
    let Outcome::Success {
        output: CommandOutput::McpServer { server },
    } = outcome
    else {
        panic!("expected McpServer");
    };
    server
}

fn assert_no_seeded(outcome: &Outcome) {
    let encoded = serde_json::to_string(outcome).expect("json");
    assert!(!encoded.contains(SEEDED), "secret value leaked: {encoded}");
}

fn assert_no_seeded_server(server: &kas_protocol::McpServerViewDto) {
    let encoded = serde_json::to_string(server).expect("json");
    assert!(!encoded.contains(SEEDED), "secret value leaked: {encoded}");
}

async fn delete_github_secret(
    ws: &mut kas_server::testing::WsStream,
    project: kas_protocol::ProjectId,
) {
    send_request(
        ws,
        RequestId(321),
        Command::ListSecrets {
            project,
            repo: None,
            env: None,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Secrets { secrets },
    } = expect_success(ws, RequestId(321)).await
    else {
        panic!("expected Secrets");
    };
    let secret = secrets
        .iter()
        .find(|item| item.name == "GITHUB_PERSONAL_ACCESS_TOKEN")
        .expect("vaulted github token");
    send_request(
        ws,
        RequestId(322),
        Command::DeleteSecret {
            secret: secret.id.clone(),
        },
    )
    .await;
    expect_success(ws, RequestId(322)).await;
}
