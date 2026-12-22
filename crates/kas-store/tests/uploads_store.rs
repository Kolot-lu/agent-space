//! SQLite-only upload checks: the V37 migration and the cascade on project delete.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use kas_app::{ProjectRepo, UploadRecord, UploadRepo};
use kas_domain::{Project, ProjectId, ProjectName, UploadId};
use kas_store::{LATEST, Store};
use rusqlite::Connection;
use time::OffsetDateTime;
use uuid::Uuid;

#[test]
fn v37_applies_on_a_v36_database() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("uploads-v36.db");
    common::load_fixture_sql(&path, 36);
    assert_eq!(common::pragma_version(&path), 36);
    kas_store::open(&path).expect("migrate v36");
    assert_eq!(common::pragma_version(&path), LATEST);
    let conn = Connection::open(&path).expect("reopen");
    let present: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'uploads')",
            [],
            |row| row.get(0),
        )
        .expect("master");
    assert!(present, "missing table uploads");
}

#[tokio::test]
async fn deleting_a_project_removes_its_unfinished_uploads() {
    let store = Store::open_in_memory().expect("store");
    let project = ProjectId::from_uuid(Uuid::from_u128(1));
    let name = ProjectName::new("Alpha").expect("name");
    let mut row = Project::new(project, name, OffsetDateTime::UNIX_EPOCH);
    row.set_root(kas_domain::test_support::abs_path("uploads-cascade"))
        .expect("root");
    store.projects().save(&row).await.expect("save project");
    let upload = UploadRecord {
        id: UploadId::from_uuid(Uuid::from_u128(2)),
        project,
        name: "big.bin".into(),
        mime: "application/octet-stream".into(),
        size: 10,
        sha256: "a".repeat(64),
        received: 4,
        updated_at: OffsetDateTime::UNIX_EPOCH,
    };
    store.uploads().save(&upload).await.expect("save upload");
    store.projects().delete(project).await.expect("delete");
    assert!(store.uploads().get(upload.id).await.expect("get").is_none());
}
