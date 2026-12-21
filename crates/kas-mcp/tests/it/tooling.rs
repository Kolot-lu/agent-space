//! Coordinator MCP server tools: names only, pending requests, worker omitted.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::LIST_BODY;
use super::common::fixture::fixture;
use super::common::http::{call_coord_tool, call_worker_tool, post_ok, router_for, tool_names};
use kas_app::NewSecret;
use kas_domain::{
    EnvBinding, EnvValue, McpServerInput, McpServerName, McpTransport, RoleFilter, SecretEnv,
    SecretName, SecretScope, SecretValue, ToolSource,
};
use kas_mcp::ToolsetKind;

const SEEDED: &str = "fake-mcp-tooling-secret-value";

#[tokio::test]
async fn list_mcp_servers_shows_secret_names_never_values() {
    let fx = fixture("kas-mcp-tooling-list").await;
    seed_secret(&fx).await;
    let secret = fx
        .app
        .secrets()
        .expect("secrets")
        .list(fx.project_id, None, None)
        .await
        .expect("list")
        .into_iter()
        .find(|item| item.name().as_str() == "GITHUB_PAT")
        .expect("named");
    fx.app
        .tooling()
        .expect("tooling")
        .add_server(
            kas_app::ProjectScope::Owner,
            fx.project_id,
            McpServerInput::new(
                McpServerName::new("github").expect("name"),
                McpTransport::Stdio {
                    command: "npx".into(),
                    args: vec!["-y".into()],
                    env: vec![
                        EnvBinding::env(
                            "GITHUB_PERSONAL_ACCESS_TOKEN",
                            EnvValue::Secret { id: secret.id() },
                        )
                        .expect("env"),
                    ],
                },
                RoleFilter::All,
            )
            .expect("input"),
            ToolSource::User,
        )
        .await
        .expect("add");
    let listed = call_coord_tool(&fx, "list_mcp_servers", "{}").await;
    assert!(listed.contains("github"), "{listed}");
    assert!(listed.contains("GITHUB_PAT"), "{listed}");
    assert!(!listed.contains(SEEDED), "{listed}");
}

#[tokio::test]
async fn request_from_catalog_is_pending_and_errors_name_secrets() {
    let fx = fixture("kas-mcp-tooling-request").await;
    seed_secret(&fx).await;
    let pending = call_coord_tool(
        &fx,
        "request_mcp_server",
        r#"{"catalog":"github","roles":["core"],"reason":"need github","secrets":{"GITHUB_PERSONAL_ACCESS_TOKEN":"GITHUB_PAT"}}"#,
    )
    .await;
    assert!(pending.contains("changeset"), "{pending}");
    assert!(
        pending.contains("waiting for the user's approval"),
        "{pending}"
    );
    assert!(!pending.contains(SEEDED), "{pending}");
    let paste = serde_json::json!({
        "mcpServers": { "paste": { "command": "npx", "env": { "TOKEN": SEEDED } } }
    })
    .to_string();
    let plain_args = serde_json::json!({
        "json": paste,
        "roles": [],
        "reason": "paste"
    })
    .to_string();
    let plain = call_coord_tool(&fx, "request_mcp_server", &plain_args).await;
    assert!(
        plain.contains("secret") || plain.contains("error"),
        "{plain}"
    );
    assert!(!plain.contains("changeset"), "{plain}");
    let missing = call_coord_tool(
        &fx,
        "request_mcp_server",
        r#"{"catalog":"github","roles":[],"reason":"need github"}"#,
    )
    .await;
    assert!(
        missing.contains("GITHUB_PERSONAL_ACCESS_TOKEN"),
        "{missing}"
    );
}

#[tokio::test]
async fn worker_toolset_omits_mcp_server_tools() {
    let fx = fixture("kas-mcp-tooling-worker").await;
    let listed = post_ok(
        router_for(&fx, ToolsetKind::Worker),
        "tok-worker",
        LIST_BODY,
    )
    .await;
    let names = tool_names(&listed);
    assert!(
        !names.iter().any(|name| name == "list_mcp_servers"),
        "{names:?}"
    );
    assert!(
        !names.iter().any(|name| name == "request_mcp_server"),
        "{names:?}"
    );
    let refused = call_worker_tool(&fx, "list_mcp_servers", "{}").await;
    assert!(
        refused.contains("not found")
            || refused.contains("unknown")
            || refused.contains("error")
            || refused.is_empty()
            || refused.contains("tool"),
        "{refused}"
    );
}

async fn seed_secret(fx: &super::common::fixture::Fixture) {
    fx.app
        .secrets()
        .expect("secrets")
        .create(
            fx.project_id,
            NewSecret {
                name: SecretName::new("GITHUB_PAT").expect("name"),
                description: "tooling pat".into(),
                roles: None,
                scope: SecretScope::Project,
                env: SecretEnv::new("default").expect("env"),
            },
            SecretValue::new(SEEDED).expect("value"),
        )
        .await
        .expect("create");
}
