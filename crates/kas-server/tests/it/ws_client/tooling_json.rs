//! `/ui` MCP JSON paste and project-scope checks. Values never appear.

use super::tooling::add_github;
use super::*;
use kas_protocol::{Command, CommandOutput, Outcome, RequestId, RoleFilterDto};

const JSON_SECRET: &str = "abcdefghijklmnopqrstuv";
const SENTRY_JSON: &str = r#"{"mcpServers":{"sentry":{"command":"npx","env":{"SENTRY_AUTH_TOKEN":"abcdefghijklmnopqrstuv"}}}}"#;

#[tokio::test]
async fn mcp_parse_and_add_from_json_omit_secret_values() {
    let (mut ws, _harness, git, agent) = connect_with_idle_agent("mcp-json").await;
    parse_sentry(&mut ws, agent.project_id.clone()).await;
    add_sentry(&mut ws, agent.project_id).await;
    let _ = git;
}

#[tokio::test]
async fn mcp_foreign_project_is_not_found() {
    let (mut ws, _harness, git, agent) = connect_with_idle_agent("mcp-scope").await;
    let _ = git;
    add_github(&mut ws, agent.project_id.clone()).await;
    let (_other_git, other) = create_other_project(&mut ws).await;

    send_request(
        &mut ws,
        RequestId(311),
        Command::ListMcpServers {
            project: other.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::McpServers { servers },
    } = expect_success(&mut ws, RequestId(311)).await
    else {
        panic!("expected McpServers");
    };
    assert!(servers.iter().all(|row| row.name != "github"));

    send_request(
        &mut ws,
        RequestId(312),
        Command::RemoveMcpServer {
            project: other,
            id: "github".into(),
        },
    )
    .await;
    let Outcome::Failure { error } = expect_success(&mut ws, RequestId(312)).await else {
        panic!("expected failure");
    };
    assert_eq!(error.code, kas_protocol::ErrorCode::NotFound);

    send_request(
        &mut ws,
        RequestId(313),
        Command::ListMcpServers {
            project: kas_protocol::ProjectId::new("00000000-0000-0000-0000-000000000099"),
        },
    )
    .await;
    let Outcome::Failure { error } = expect_success(&mut ws, RequestId(313)).await else {
        panic!("expected failure");
    };
    assert_eq!(error.code, kas_protocol::ErrorCode::NotFound);
}

async fn parse_sentry(ws: &mut kas_server::testing::WsStream, project: kas_protocol::ProjectId) {
    send_request(
        ws,
        RequestId(305),
        Command::ParseMcpJson {
            project,
            text: SENTRY_JSON.into(),
        },
    )
    .await;
    let parsed = expect_success(ws, RequestId(305)).await;
    assert!(
        !serde_json::to_string(&parsed)
            .expect("json")
            .contains(JSON_SECRET)
    );
    let Outcome::Success {
        output: CommandOutput::McpJsonParsed { parsed },
    } = parsed
    else {
        panic!("expected McpJsonParsed");
    };
    assert!(
        parsed
            .vault_keys
            .iter()
            .any(|key| key == "SENTRY_AUTH_TOKEN")
    );
}

async fn add_sentry(ws: &mut kas_server::testing::WsStream, project: kas_protocol::ProjectId) {
    send_request(
        ws,
        RequestId(306),
        Command::AddMcpServersFromJson {
            project,
            text: SENTRY_JSON.into(),
            roles: RoleFilterDto::All,
        },
    )
    .await;
    let from_json = expect_success(ws, RequestId(306)).await;
    assert!(
        !serde_json::to_string(&from_json)
            .expect("json")
            .contains(JSON_SECRET)
    );
    let Outcome::Success {
        output: CommandOutput::McpJsonAdded { moved },
    } = from_json
    else {
        panic!("expected McpJsonAdded");
    };
    assert!(moved.iter().any(|key| key == "SENTRY_AUTH_TOKEN"));
}

async fn create_other_project(
    ws: &mut kas_server::testing::WsStream,
) -> (tempfile::TempDir, kas_protocol::ProjectId) {
    let dir = make_git_dir();
    let path = dir.path().display().to_string();
    send_request(
        ws,
        RequestId(309),
        Command::CreateProject {
            name: "Other".into(),
            path,
            description: None,
            icon: None,
        },
    )
    .await;
    let id = expect_project_response(ws, RequestId(309)).await;
    (dir, id)
}
