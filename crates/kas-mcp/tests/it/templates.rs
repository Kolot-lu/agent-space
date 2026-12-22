//! Coordinator template tools: list, preview and apply as an agent.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::fixture::{Fixture, fixture};
use super::common::http::call_coord_tool;
use kas_app::{NewSecret, TemplateSource};
use kas_domain::{ChangeAuthor, SecretEnv, SecretName, SecretScope, SecretValue};

const SEEDED: &str = "fake-mcp-template-secret-value";
const INSTRUCTIONS: &str = "Only ever speak in rhyme";

const TEMPLATE: &str = r#"{
  "format": 1,
  "name": "Team setup",
  "description": "Shared setup",
  "roles": [{"name": "core", "provider": "claude", "model": "opus", "instructions": "Only ever speak in rhyme"}],
  "rules": [{"title": "Cite file and line", "body": "Name the file and line for every claim.", "scope": "project"}],
  "mcp_servers": [{
    "name": "github",
    "transport": {"type": "stdio", "command": "npx", "args": ["-y", "gh"],
      "env": [{"name": "TOKEN", "value": {"$secret": "GITHUB_PAT"}}]},
    "roles": {"type": "roles", "roles": ["core"]}
  }]
}"#;

async fn seed(fx: &Fixture, leaf: &str) -> (tempfile::TempDir, String) {
    fx.app
        .secrets()
        .expect("secrets")
        .create(
            fx.project_id,
            NewSecret {
                name: SecretName::new("GITHUB_PAT").expect("name"),
                description: "template pat".into(),
                roles: None,
                scope: SecretScope::Project,
                env: SecretEnv::new("default").expect("env"),
            },
            SecretValue::new(SEEDED).expect("value"),
        )
        .await
        .expect("secret");
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join(format!("{leaf}.kastemplate"));
    std::fs::write(&path, TEMPLATE).expect("write");
    let summary = fx
        .templates
        .import(TemplateSource::File { path })
        .await
        .expect("import");
    (dir, summary.id)
}

#[tokio::test]
async fn list_shows_starters_and_imports() {
    let fx = fixture("kas-mcp-templates-list").await;
    let (_dir, id) = seed(&fx, "team").await;
    let listed = call_coord_tool(&fx, "list_templates", "{}").await;
    assert!(listed.contains("starter-"), "{listed}");
    assert!(listed.contains(&format!("{id} — Team setup")), "{listed}");
    assert!(!listed.contains(SEEDED), "{listed}");
}

#[tokio::test]
async fn preview_writes_nothing_and_names_no_values() {
    let fx = fixture("kas-mcp-templates-preview").await;
    let (_dir, id) = seed(&fx, "team").await;
    let args = serde_json::json!({ "template": id }).to_string();
    let preview = call_coord_tool(&fx, "preview_template", &args).await;
    assert!(preview.contains("+ Role core"), "{preview}");
    assert!(preview.contains("+ MCP server github"), "{preview}");
    assert!(!preview.contains(SEEDED), "{preview}");
    assert!(!preview.contains(INSTRUCTIONS), "{preview}");
    let changesets = fx
        .app
        .changesets()
        .expect("changesets")
        .list(fx.project_id, false, 10)
        .await
        .expect("list");
    assert!(changesets.is_empty(), "preview wrote {changesets:?}");
}

#[tokio::test]
async fn apply_is_authored_by_the_agent_and_sensitive_items_wait() {
    let fx = fixture("kas-mcp-templates-apply").await;
    let (_dir, id) = seed(&fx, "team").await;
    let args = serde_json::json!({ "template": id }).to_string();
    let report = call_coord_tool(&fx, "apply_template", &args).await;
    assert!(report.contains("changeset"), "{report}");
    assert!(!report.contains("failed: "), "{report}");
    assert!(!report.contains(SEEDED), "{report}");
    let changesets = fx
        .app
        .changesets()
        .expect("changesets")
        .list(fx.project_id, false, 10)
        .await
        .expect("list");
    assert_eq!(changesets.len(), 1, "{changesets:?}");
    assert_eq!(
        changesets[0].author(),
        &ChangeAuthor::Agent { agent: fx.coord_id }
    );
    let servers = fx
        .app
        .tooling()
        .expect("tooling")
        .list_servers(kas_app::ProjectScope::Owner, fx.project_id)
        .await
        .expect("servers");
    assert!(
        servers
            .iter()
            .all(|server| server.name.as_str() != "github"),
        "the server must wait for approval: {servers:?}"
    );
}
