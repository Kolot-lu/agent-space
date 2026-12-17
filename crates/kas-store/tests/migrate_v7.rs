//! Migration V6 → V7 adds coordinator edit switch and identity undo table.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use kas_app::{ProjectIdentityUndoRepo, ProjectRepo};
use kas_domain::test_support::abs_path;
use kas_domain::{ProjectIcon, ProjectIdentity, ProjectName};
use rusqlite::Connection;
use std::path::Path;

const PROJECT_ID: &str = "22222222-2222-4222-8222-222222222222";

#[tokio::test]
async fn v6_to_v7_defaults_coordinator_flag_and_adds_undo_table() {
    let dir = common::temp_dir("kas-v7-mig");
    let path = dir.join("migrate.db");
    write_v6_db(&path);
    let store = kas_store::open(&path).expect("migrate v6→v7");
    let project = store
        .projects()
        .get(PROJECT_ID.parse().expect("id"))
        .await
        .expect("get")
        .expect("present");
    assert!(project.coordinator_can_edit_identity());
    assert_eq!(common::pragma_version(&path), 8);
    assert!(undo_table_exists(&path));
    assert!(command_limits_table_exists(&path));
    let previous = ProjectIdentity {
        name: ProjectName::new("Legacy").unwrap(),
        description: None,
        icon: ProjectIcon::Monogram,
    };
    store
        .identity_undo()
        .save(project.id(), &previous)
        .await
        .expect("save undo");
    let taken = store
        .identity_undo()
        .take(project.id())
        .await
        .expect("take")
        .expect("present");
    assert_eq!(taken.name.as_str(), "Legacy");
    let _ = std::fs::remove_dir_all(&dir);
}

fn write_v6_db(path: &Path) {
    let conn = Connection::open(path).expect("create");
    conn.execute_batch(
        r"
        CREATE TABLE projects (
            id TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            created_at_nanos INTEGER NOT NULL,
            repos_json TEXT NOT NULL DEFAULT '[]',
            root TEXT NOT NULL DEFAULT '',
            description TEXT,
            icon_kind TEXT NOT NULL DEFAULT 'monogram',
            icon_value TEXT,
            icon_color TEXT,
            isolation TEXT NOT NULL DEFAULT 'worktrees'
        );
        ",
    )
    .expect("v6 tables");
    let root = abs_path("old-project");
    conn.execute(
        "INSERT INTO projects (id, name, created_at_nanos, repos_json, root, isolation)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![
            PROJECT_ID,
            "Legacy",
            0i64,
            "[]",
            root.to_string_lossy().as_ref(),
            "in_place"
        ],
    )
    .expect("project");
    conn.pragma_update(None, "user_version", 6u32).expect("v6");
}

fn undo_table_exists(path: &Path) -> bool {
    table_exists(path, "project_identity_undo")
}

fn command_limits_table_exists(path: &Path) -> bool {
    table_exists(path, "settings_command_limits")
}

fn table_exists(path: &Path, name: &str) -> bool {
    let count: i64 = Connection::open(path)
        .expect("reopen")
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
            [name],
            |row| row.get(0),
        )
        .expect("count");
    count == 1
}
