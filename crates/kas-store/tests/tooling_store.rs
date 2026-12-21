//! SQLite-only tooling checks: secret payloads and the V25 migration.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use kas_app::ProjectRepo;
use kas_app::ports::ToolingRepo;
use kas_domain::test_support::abs_path;
use kas_domain::{
    EnvBinding, EnvValue, McpServerConfig, McpServerId, McpServerInput, McpServerName,
    McpTransport, Project, ProjectId, ProjectName, RoleFilter, SecretId, ToolSource,
};
use kas_store::LATEST;
use rusqlite::Connection;
use time::OffsetDateTime;
use uuid::Uuid;

#[tokio::test]
async fn secret_env_payload_stores_id_only() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("kas.db");
    let store = kas_store::open(&path).expect("store");
    let project = ProjectId::from_uuid(Uuid::from_u128(81));
    let mut entity = Project::new(
        project,
        ProjectName::new("ToolSec").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    entity.set_root(abs_path("tooling-secret")).expect("root");
    store.projects().save(&entity).await.expect("project");
    let secret = SecretId::from_uuid(Uuid::from_u128(9));
    let env = EnvBinding::env("TOKEN", EnvValue::Secret { id: secret }).expect("env");
    let input = McpServerInput::new(
        McpServerName::new("github").expect("name"),
        McpTransport::Stdio {
            command: "npx".into(),
            args: vec![],
            env: vec![env],
        },
        RoleFilter::All,
    )
    .expect("input");
    let server = McpServerConfig::new(
        McpServerId::from_uuid(Uuid::from_u128(3)),
        project,
        input,
        true,
        ToolSource::User,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("server");
    store.tooling().save_server(&server).await.expect("save");
    let conn = Connection::open(&path).expect("reopen");
    let payload: String = conn
        .query_row(
            "SELECT payload FROM mcp_servers WHERE id = ?1",
            [server.id().to_string()],
            |row| row.get(0),
        )
        .expect("payload");
    let json: serde_json::Value = serde_json::from_str(&payload).expect("json");
    let binding = &json["transport"]["env"][0]["value"];
    assert_eq!(binding["type"], "secret");
    assert_eq!(binding["id"], secret.to_string());
    assert!(binding.get("value").is_none());
}

#[test]
fn v25_applies_on_a_v24_database() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("fixture.db");
    common::load_fixture_sql(&path, 24);
    assert_eq!(common::pragma_version(&path), 24);
    let _store = kas_store::open(&path).expect("migrate v24");
    assert_eq!(common::pragma_version(&path), LATEST);
    let conn = Connection::open(&path).expect("reopen");
    for table in ["mcp_servers", "skills", "task_skills"] {
        let found: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |row| row.get(0),
            )
            .expect("master");
        assert_eq!(found, 1, "missing table {table}");
    }
}
