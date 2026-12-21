//! Tooling service behaviour on fakes.

use super::support::{add_github, fixture, owner, role, stdio_input};
use kas_app::ports::ToolingRepo;
use kas_app::{AppError, ProjectScope, parse_mcp_json};
use kas_domain::ToolSource;

#[tokio::test]
async fn stored_config_wins_over_repo_file() {
    let fx = fixture().await;
    add_github(&fx).await;
    fx.files.set_content(
        ".mcp.json",
        r#"{"mcpServers":{"github":{"command":"other","args":[]},"playwright":{"command":"npx","args":["-y","@playwright/mcp"]}}}"#,
    );
    let listed = fx
        .tooling
        .list_servers(owner(), fx.project)
        .await
        .expect("list");
    let github = listed
        .iter()
        .find(|item| item.name.as_str() == "github")
        .expect("github");
    assert!(matches!(github.source, ToolSource::User));
    assert!(matches!(
        github.transport,
        kas_app::TransportView::Stdio { ref command, .. } if command == "npx"
    ));
    let playwright = listed
        .iter()
        .find(|item| item.name.as_str() == "playwright")
        .expect("playwright");
    assert!(matches!(playwright.source, ToolSource::Repo { .. }));
    assert_eq!(
        fx.repo
            .list_servers(fx.project)
            .await
            .expect("stored")
            .len(),
        1
    );
}

#[tokio::test]
async fn kas_duplicate_and_foreign_project() {
    let fx = fixture().await;
    let kas = fx
        .tooling
        .add_server(
            owner(),
            fx.project,
            stdio_input("kas", Vec::new()),
            ToolSource::User,
        )
        .await
        .expect_err("kas");
    assert!(matches!(kas, AppError::Validation(_)));
    add_github(&fx).await;
    let dup = fx
        .tooling
        .add_server(
            owner(),
            fx.project,
            stdio_input("github", Vec::new()),
            ToolSource::User,
        )
        .await
        .expect_err("dup");
    assert!(matches!(dup, AppError::AlreadyExists { .. }));
    let foreign = fx
        .tooling
        .list_servers(ProjectScope::Project(fx.other), fx.project)
        .await
        .expect_err("foreign");
    let missing = fx
        .tooling
        .list_servers(
            owner(),
            kas_domain::ProjectId::from_uuid(uuid::Uuid::from_u128(99)),
        )
        .await
        .expect_err("missing");
    assert!(matches!(
        foreign,
        AppError::NotFound {
            entity: "project",
            ..
        }
    ));
    assert!(matches!(
        missing,
        AppError::NotFound {
            entity: "project",
            ..
        }
    ));
}

#[test]
fn parse_accepts_three_shapes() {
    assert_eq!(
        parse_mcp_json(r#"{"mcpServers":{"github":{"command":"npx"}}}"#)
            .expect("mcpServers")
            .len(),
        1
    );
    assert_eq!(
        parse_mcp_json(r#"{"servers":{"playwright":{"command":"npx"}}}"#)
            .expect("servers")
            .len(),
        1
    );
    assert_eq!(
        parse_mcp_json(r#"{"name":"figma","type":"http","url":"https://mcp.figma.com/mcp"}"#)
            .expect("one")
            .len(),
        1
    );
}

#[tokio::test]
async fn repo_kas_entry_is_skipped() {
    let fx = fixture().await;
    fx.files.set_content(
        ".mcp.json",
        r#"{"mcpServers":{"kas":{"command":"npx"},"playwright":{"command":"npx"}}}"#,
    );
    let listed = fx
        .tooling
        .list_servers(owner(), fx.project)
        .await
        .expect("list");
    assert!(listed.iter().all(|item| item.name.as_str() != "kas"));
    assert!(listed.iter().any(|item| item.name.as_str() == "playwright"));
    let launch = fx
        .tooling
        .servers_for_launch(owner(), fx.project, &role("core"))
        .await
        .expect("launch");
    assert!(
        launch
            .servers
            .iter()
            .all(|item| item.name.as_str() != "kas")
    );
    assert!(
        launch
            .skipped
            .iter()
            .any(|(name, reason)| name == "kas" && reason.contains("kas"))
    );
}
