//! Secret vaulting, redaction and proposal rules for MCP servers.

use super::support::{LEAK, agent_author, fixture, name, owner, plain, role, stdio_input};
use kas_app::ports::ToolingRepo;
use kas_app::{AppError, parse_mcp_json};
use kas_domain::{ChangeAuthor, ChangeKind, McpTransport};

#[tokio::test]
async fn pasted_json_moves_secrets_and_keeps_flags() {
    let fx = fixture().await;
    let shapes = [
        format!(
            r#"{{"mcpServers":{{"github":{{"command":"npx","args":[],"env":{{"TOKEN":"{LEAK}","DEBUG":"1"}}}}}}}}"#
        ),
        format!(
            r#"{{"servers":{{"playwright":{{"command":"npx","env":{{"API_KEY":"{LEAK}","MODE":"dev"}}}}}}}}"#
        ),
        format!(
            r#"{{"name":"figma","url":"https://mcp.figma.com/mcp","headers":{{"Authorization":"{LEAK}","X-Trace":"1"}}}}"#
        ),
    ];
    for (index, text) in shapes.iter().enumerate() {
        let parsed = parse_mcp_json(text).expect("parse");
        assert_eq!(parsed.len(), 1);
        assert_ne!(parsed[0].secret_keys.len(), 0);
        let moved = fx
            .tooling
            .add_from_json(owner(), fx.project, text)
            .await
            .expect("add json");
        assert_ne!(moved.len(), 0, "shape {index}");
    }
    let listed = fx
        .tooling
        .list_servers(owner(), fx.project)
        .await
        .expect("list");
    let json = format!("{listed:?}");
    assert!(!json.contains(LEAK), "{json}");
    let stored = fx.repo.list_servers(fx.project).await.expect("stored");
    let stored_json = serde_json::to_string(&stored).expect("json");
    assert!(!stored_json.contains(LEAK), "{stored_json}");
    let secrets = fx
        .secrets
        .list(fx.project, None, None)
        .await
        .expect("secrets");
    assert!(
        secrets
            .iter()
            .any(|item| item.name().as_str() == "GITHUB_TOKEN")
    );
    let github = stored
        .iter()
        .find(|item| item.name().as_str() == "github")
        .expect("github");
    assert!(matches!(github.transport(), McpTransport::Stdio { .. }));
    let McpTransport::Stdio { env, .. } = github.transport() else {
        return;
    };
    assert!(env.iter().any(|item| item.name() == "DEBUG"));
    assert!(env.iter().any(|item| {
        matches!(item.value(), kas_domain::EnvValue::Secret { .. }) && item.name() == "TOKEN"
    }));
}

#[tokio::test]
async fn views_events_and_changesets_hide_secret_values() {
    let fx = fixture().await;
    let text =
        format!(r#"{{"mcpServers":{{"github":{{"command":"npx","env":{{"TOKEN":"{LEAK}"}}}}}}}}"#);
    fx.tooling
        .add_from_json(owner(), fx.project, &text)
        .await
        .expect("add");
    let views = fx
        .tooling
        .list_servers(owner(), fx.project)
        .await
        .expect("list");
    assert!(!format!("{views:?}").contains(LEAK));
    let events = format!("{:?}", fx.bus.published());
    assert!(!events.contains(LEAK), "{events}");
    let err = fx
        .changesets
        .propose(
            fx.project,
            agent_author(&fx),
            "add".into(),
            vec![ChangeKind::AddMcpServer {
                input: stdio_input("playwright", vec![plain("TOKEN", LEAK)]),
            }],
        )
        .await
        .expect_err("agent secret");
    assert!(matches!(err, AppError::Validation(_)));
    assert!(
        fx.secrets
            .list(fx.project, None, None)
            .await
            .expect("secrets")
            .iter()
            .all(|item| item.name().as_str() != "PLAYWRIGHT_TOKEN")
    );
}

#[tokio::test]
async fn user_proposal_vaults_plain_token() {
    let fx = fixture().await;
    let sheet = fx
        .changesets
        .propose(
            fx.project,
            ChangeAuthor::User,
            "add".into(),
            vec![ChangeKind::AddMcpServer {
                input: stdio_input("playwright", vec![plain("TOKEN", LEAK)]),
            }],
        )
        .await
        .expect("propose");
    let sheet_json = serde_json::to_string(&sheet).expect("json");
    assert!(!sheet_json.contains(LEAK), "{sheet_json}");
    let stored = fx.repo.list_servers(fx.project).await.expect("stored");
    let playwright = stored
        .iter()
        .find(|item| item.name().as_str() == "playwright")
        .expect("playwright");
    match playwright.transport() {
        McpTransport::Stdio { env, .. } => assert!(env.iter().any(|item| {
            matches!(item.value(), kas_domain::EnvValue::Secret { .. }) && item.name() == "TOKEN"
        })),
        McpTransport::Http { .. } => {
            assert!(matches!(playwright.transport(), McpTransport::Stdio { .. }));
        }
    }
}

#[tokio::test]
async fn launch_filters_resolves_and_skips_missing_secrets() {
    let fx = fixture().await;
    fx.tooling
        .add_from_json(
            owner(),
            fx.project,
            &format!(
                r#"{{"mcpServers":{{"github":{{"command":"npx","env":{{"TOKEN":"{LEAK}","DEBUG":"1"}}}}}}}}"#
            ),
        )
        .await
        .expect("add");
    fx.tooling
        .add_server(
            owner(),
            fx.project,
            kas_domain::McpServerInput::new(
                name("playwright"),
                McpTransport::Stdio {
                    command: "npx".into(),
                    args: Vec::new(),
                    env: Vec::new(),
                },
                kas_domain::RoleFilter::Roles(vec![role("ui")]),
            )
            .expect("input"),
            kas_domain::ToolSource::User,
        )
        .await
        .expect("playwright");
    fx.tooling
        .set_server_enabled(owner(), fx.project, &name("playwright"), false)
        .await
        .expect("disable");
    let launch = fx
        .tooling
        .servers_for_launch(owner(), fx.project, &role("core"))
        .await
        .expect("launch");
    assert_eq!(launch.servers.len(), 1);
    assert_eq!(launch.servers[0].name.as_str(), "github");
    let debug = format!("{:?}", launch.servers[0]);
    assert!(!debug.contains(LEAK), "{debug}");
    assert!(matches!(
        launch.servers[0].transport,
        kas_app::LaunchTransport::Stdio { .. }
    ));
    if let kas_app::LaunchTransport::Stdio { env, .. } = &launch.servers[0].transport {
        assert_eq!(env.get("TOKEN").map(String::as_str), Some(LEAK));
        assert_eq!(env.get("DEBUG").map(String::as_str), Some("1"));
    }
    let stored = fx.repo.list_servers(fx.project).await.expect("stored");
    let github = stored
        .iter()
        .find(|item| item.name().as_str() == "github")
        .expect("github");
    if let McpTransport::Stdio { env, .. } = github.transport() {
        for binding in env {
            if let kas_domain::EnvValue::Secret { id } = binding.value() {
                fx.secrets
                    .delete(owner(), *id)
                    .await
                    .expect("delete secret");
            }
        }
    }
    let skipped = fx
        .tooling
        .servers_for_launch(owner(), fx.project, &role("core"))
        .await
        .expect("launch");
    assert_eq!(skipped.servers.len(), 0);
    assert_eq!(skipped.skipped[0].0, "github");
}

#[tokio::test]
async fn user_repaste_updates_existing_secret_value() {
    let fx = fixture().await;
    let first =
        format!(r#"{{"mcpServers":{{"github":{{"command":"npx","env":{{"TOKEN":"{LEAK}"}}}}}}}}"#);
    fx.tooling
        .add_from_json(owner(), fx.project, &first)
        .await
        .expect("first");
    let before = secret_id(&fx).await;
    let rotated = "rotated-secret-mcp-token-value";
    fx.tooling
        .remove_server(owner(), fx.project, &name("github"))
        .await
        .expect("remove");
    let second = format!(
        r#"{{"mcpServers":{{"github":{{"command":"npx","env":{{"TOKEN":"{rotated}"}}}}}}}}"#
    );
    fx.tooling
        .add_from_json(owner(), fx.project, &second)
        .await
        .expect("repaste");
    assert_eq!(secret_id(&fx).await, before);
    let launch = fx
        .tooling
        .servers_for_launch(owner(), fx.project, &role("core"))
        .await
        .expect("launch");
    assert!(matches!(
        &launch.servers[0].transport,
        kas_app::LaunchTransport::Stdio { env, .. }
            if env.get("TOKEN").map(String::as_str) == Some(rotated)
    ));
}

async fn secret_id(fx: &super::support::Fx) -> kas_domain::SecretId {
    let stored = fx.repo.list_servers(fx.project).await.expect("stored");
    let github = stored
        .iter()
        .find(|item| item.name().as_str() == "github")
        .expect("github");
    match github.transport() {
        McpTransport::Stdio { env, .. } => env.iter().find_map(|item| match item.value() {
            kas_domain::EnvValue::Secret { id } if item.name() == "TOKEN" => Some(*id),
            _ => None,
        }),
        McpTransport::Http { .. } => None,
    }
    .expect("secret")
}
