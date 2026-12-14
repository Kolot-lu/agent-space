//! Migration V5 → V6 backfills project root/isolation and agent `workspace_kind`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{AgentRepo, ProjectRepo};
use kas_domain::{AgentWorkspace, IsolationMode, ProjectIcon};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

const PROJECT_ID: &str = "22222222-2222-4222-8222-222222222222";
const AGENT_ID: &str = "33333333-3333-4333-8333-333333333333";

#[tokio::test]
async fn v5_to_v6_backfills_project_and_agent() {
    let dir = temp_dir("kas-v6-mig");
    let path = dir.join("migrate.db");
    write_v5_db(&path);
    let store = kas_store::open(&path).expect("migrate v5→v6");
    let project = store
        .projects()
        .get(PROJECT_ID.parse().expect("id"))
        .await
        .expect("get")
        .expect("present");
    assert_eq!(project.root(), PathBuf::from("/tmp/old-project").as_path());
    assert_eq!(project.isolation(), IsolationMode::Worktrees);
    assert!(matches!(project.icon(), ProjectIcon::Monogram));
    assert_eq!(project.repos().len(), 1);
    assert_eq!(pragma_version(&path), 6);
    assert_eq!(workspace_kind(&path), "worktree");
    let agent = store
        .agents()
        .get(AGENT_ID.parse().expect("agent id"))
        .await
        .expect("get agent")
        .expect("agent present");
    assert!(matches!(
        agent.workspace(),
        Some(AgentWorkspace::Worktree { cwd, .. }) if cwd == PathBuf::from("/tmp/wt").as_path()
    ));
    let _ = std::fs::remove_dir_all(&dir);
}

fn temp_dir(prefix: &str) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("{prefix}-{stamp}"));
    std::fs::create_dir_all(&dir).expect("temp");
    dir
}

fn write_v5_db(path: &Path) {
    let conn = Connection::open(path).expect("create");
    conn.execute_batch(
        r"
        CREATE TABLE projects (
            id TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            created_at_nanos INTEGER NOT NULL,
            repos_json TEXT NOT NULL DEFAULT '[]'
        );
        CREATE TABLE agents (
            id TEXT PRIMARY KEY NOT NULL,
            project_id TEXT NOT NULL,
            name TEXT NOT NULL,
            payload TEXT NOT NULL,
            UNIQUE (project_id, name)
        );
        CREATE TABLE provider_model_catalog (
            provider TEXT PRIMARY KEY NOT NULL,
            provider_version TEXT,
            discovered_at TEXT NOT NULL,
            models TEXT NOT NULL
        );
        ",
    )
    .expect("v5 tables");
    let repos_json = format!(
        r#"[{{"id":"11111111-1111-4111-8111-111111111111","project_id":"{PROJECT_ID}","name":"main","path":"/tmp/old-project","default_branch":"main","remote":null,"roles":[]}}]"#
    );
    conn.execute(
        "INSERT INTO projects (id, name, created_at_nanos, repos_json) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![PROJECT_ID, "Legacy", 0i64, repos_json],
    )
    .expect("project");
    let payload = format!(
        r#"{{"id":"{AGENT_ID}","project_id":"{PROJECT_ID}","name":"worker","role":"core","kind":"worker","model":{{"provider":"claude","model":"opus"}},"permission_mode":"manual","status":{{"type":"created"}},"session_id":null,"worktree_path":"/tmp/wt","token_usage":{{"input":0,"output":0,"cache_read":0,"cache_write":0}}}}"#
    );
    conn.execute(
        "INSERT INTO agents (id, project_id, name, payload) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![AGENT_ID, PROJECT_ID, "worker", payload],
    )
    .expect("agent");
    conn.pragma_update(None, "user_version", 5u32).expect("v5");
}

fn pragma_version(path: &Path) -> u32 {
    Connection::open(path)
        .expect("reopen")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("version")
}

fn workspace_kind(path: &Path) -> String {
    Connection::open(path)
        .expect("reopen")
        .query_row(
            "SELECT workspace_kind FROM agents WHERE id = ?1",
            [AGENT_ID],
            |row| row.get(0),
        )
        .expect("workspace_kind")
}
