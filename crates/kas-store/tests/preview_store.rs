//! SQLite-only preview checks: the V38 migration and the cascades.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use kas_app::{AgentRepo, AttachmentRepo, PreviewRepo, ProjectRepo, ScreenshotLink};
use kas_domain::{AgentId, Attachment, AttachmentId, ProjectId};
use kas_store::{LATEST, Store};
use rusqlite::Connection;
use time::OffsetDateTime;
use uuid::Uuid;

#[test]
fn v38_applies_on_a_v37_database() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("preview-v37.db");
    common::load_fixture_sql(&path, 37);
    assert_eq!(common::pragma_version(&path), 37);
    kas_store::open(&path).expect("migrate v37");
    assert_eq!(common::pragma_version(&path), LATEST);
    let conn = Connection::open(&path).expect("reopen");
    for table in ["preview_screenshots", "preview_settings"] {
        let present: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                [table],
                |row| row.get(0),
            )
            .expect("master");
        assert!(present, "missing table {table}");
    }
}

async fn seeded() -> (Store, AgentId, Attachment) {
    let store = Store::open_in_memory().expect("store");
    let (agent, shot) = seed_into(&store).await;
    let shot = store
        .attachments()
        .get(shot)
        .await
        .expect("get")
        .expect("attachment");
    (store, agent, shot)
}

async fn seed_into(store: &Store) -> (AgentId, AttachmentId) {
    let project = ProjectId::from_uuid(Uuid::from_u128(1));
    let row = common::sample_project(project, "preview-cascade");
    store.projects().save(&row).await.expect("project");
    let agent = AgentId::from_uuid(Uuid::from_u128(2));
    let worker = common::sample_worker(agent, project, "ann");
    store.agents().save(&worker).await.expect("agent");
    let shot = Attachment::new(
        AttachmentId::from_uuid(Uuid::from_u128(3)),
        project,
        "shot.png".into(),
        "image/png".into(),
        1,
        "a".repeat(64),
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("attachment");
    store.attachments().save(&shot).await.expect("attachment");
    let link = ScreenshotLink {
        attachment: shot.id(),
        agent,
        port: 3000,
        path: "/".into(),
        created_at: OffsetDateTime::UNIX_EPOCH,
    };
    store.preview().save_screenshot(&link).await.expect("link");
    (agent, shot.id())
}

#[tokio::test]
async fn deleting_the_agent_drops_its_links() {
    let (store, agent, _shot) = seeded().await;
    assert_eq!(
        store
            .preview()
            .list_screenshots(agent, 10)
            .await
            .unwrap()
            .len(),
        1
    );
    store.agents().delete(agent).await.expect("delete agent");
    let left = store.preview().list_screenshots(agent, 10).await.unwrap();
    assert_eq!(left.len(), 0);
}

#[tokio::test]
async fn deleting_the_project_drops_attachments_and_links() {
    let (store, agent, _shot) = seeded().await;
    let project = ProjectId::from_uuid(Uuid::from_u128(1));
    store
        .projects()
        .delete(project)
        .await
        .expect("delete project");
    let left = store.preview().list_screenshots(agent, 10).await.unwrap();
    assert_eq!(left.len(), 0);
}

#[test]
fn deleting_the_attachment_row_drops_its_link() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("preview-cascade.db");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime");
    let store = kas_store::open(&path).expect("open");
    let (agent, shot) = runtime.block_on(seed_into(&store));
    let conn = Connection::open(&path).expect("raw");
    conn.pragma_update(None, "foreign_keys", true).expect("fk");
    let before: i64 = conn
        .query_row("SELECT COUNT(*) FROM preview_screenshots", [], |row| {
            row.get(0)
        })
        .expect("count");
    assert_eq!(before, 1);
    conn.execute("DELETE FROM attachments WHERE id = ?1", [shot.to_string()])
        .expect("delete attachment");
    let after: i64 = conn
        .query_row("SELECT COUNT(*) FROM preview_screenshots", [], |row| {
            row.get(0)
        })
        .expect("count");
    assert_eq!(after, 0, "link of agent {agent} must cascade");
}
