//! `projects.storage_path` round-trip and migrated rows.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use kas_app::{ProjectRepo, StorageMarks};
use kas_domain::test_support::abs_path;
use kas_domain::{Project, ProjectId, ProjectName};
use kas_store::open_in_memory;
use time::OffsetDateTime;
use uuid::Uuid;

#[tokio::test]
async fn storage_path_round_trips_and_old_rows_load_as_none() {
    let store = open_in_memory().expect("store");
    let id = ProjectId::from_uuid(Uuid::from_u128(3));
    let mut project = Project::new(
        id,
        ProjectName::new("Store").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    project
        .set_root(abs_path("storage-path-root"))
        .expect("root");
    store.projects().save(&project).await.expect("save");
    let loaded = store.projects().get(id).await.expect("get").expect("row");
    assert!(loaded.storage_path().is_none());

    let zone = abs_path("storage-path-zone");
    project.set_storage_path(Some(zone.clone())).expect("path");
    store
        .projects()
        .save(&project)
        .await
        .expect("save override");
    let loaded = store.projects().get(id).await.expect("get").expect("row");
    assert_eq!(loaded.storage_path(), Some(zone.as_path()));

    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("fixture.db");
    common::load_fixture_sql(&path, 14);
    let migrated = kas_store::open(&path).expect("migrate v14");
    let projects = migrated.projects().list().await.expect("list");
    assert_eq!(projects.len(), 1);
    assert!(projects[0].storage_path().is_none());
}

#[tokio::test]
async fn delete_data_removes_storage_marks() {
    let store = open_in_memory().expect("store");
    let id = ProjectId::from_uuid(Uuid::from_u128(4));
    let mut project = Project::new(
        id,
        ProjectName::new("Marks").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    project
        .set_root(abs_path("storage-marks-root"))
        .expect("root");
    store.projects().save(&project).await.expect("save");
    store
        .storage_marks()
        .set_auto_since(id, "tmp/worker", OffsetDateTime::UNIX_EPOCH)
        .await
        .expect("mark");
    store.projects().delete_data(id).await.expect("delete");
    let leftover = store.storage_marks().get_all(id).await.expect("marks");
    assert_eq!(leftover.len(), 0);
}
