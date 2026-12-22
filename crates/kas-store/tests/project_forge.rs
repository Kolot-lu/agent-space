//! Forge settings survive a restart: they are stored with the project row.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ProjectRepo;
use kas_domain::{ForgeSettings, Project, ProjectId, ProjectName};
use rusqlite::Connection;
use time::OffsetDateTime;
use uuid::Uuid;

fn project() -> Project {
    Project::new(
        ProjectId::from_uuid(Uuid::from_u128(0xA1)),
        ProjectName::new("Forge").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    )
}

fn connected() -> ForgeSettings {
    let mut value = serde_json::to_value(ForgeSettings::new()).expect("json");
    value["connection"] = serde_json::json!({
        "kind": "github",
        "api_base": "https://api.github.com/",
        "token": Uuid::from_u128(0xB2).to_string(),
        "account": null,
    });
    value["import_label"] = serde_json::json!("kas");
    serde_json::from_value(value).expect("settings")
}

#[tokio::test]
async fn forge_settings_come_back_from_a_reopened_database() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("kas.db");
    let mut saved = project();
    saved.set_forge(connected());
    {
        let store = kas_store::open(&path).expect("open");
        store.projects().save(&saved).await.expect("save");
    }
    let reopened = kas_store::open(&path).expect("reopen");
    let loaded = reopened
        .projects()
        .get(saved.id())
        .await
        .expect("get")
        .expect("project");
    assert_eq!(loaded.forge(), saved.forge());
    assert_eq!(loaded.forge().import_label(), Some("kas"));
    let listed = reopened.projects().list().await.expect("list");
    assert_eq!(listed[0].forge(), saved.forge());
}

#[tokio::test]
async fn disconnecting_clears_the_stored_settings() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("kas.db");
    let store = kas_store::open(&path).expect("open");
    let mut saved = project();
    saved.set_forge(connected());
    store.projects().save(&saved).await.expect("save");
    saved.set_forge(ForgeSettings::new());
    store.projects().save(&saved).await.expect("save again");
    let loaded = store
        .projects()
        .get(saved.id())
        .await
        .expect("get")
        .expect("project");
    assert_eq!(*loaded.forge(), ForgeSettings::new());
    let raw: Option<String> = Connection::open(&path)
        .expect("raw")
        .query_row("SELECT forge_json FROM projects", [], |row| row.get(0))
        .expect("row");
    assert_eq!(raw, None, "not connected is NULL");
}

#[tokio::test]
async fn row_without_forge_json_loads_as_not_connected() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("kas.db");
    drop(kas_store::open(&path).expect("open"));
    Connection::open(&path)
        .expect("raw")
        .execute(
            "INSERT INTO projects (id, name, created_at_nanos) VALUES (?1, 'Old', 0)",
            [project().id().to_string()],
        )
        .expect("insert old row");
    let store = kas_store::open(&path).expect("reopen");
    let loaded = store
        .projects()
        .get(project().id())
        .await
        .expect("get")
        .expect("project");
    assert_eq!(*loaded.forge(), ForgeSettings::new());
}
