//! Old stored rule checks still load after reference validation landed.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::{MemoryRepo, ProjectRepo, RuleRepo};
use kas_domain::test_support::abs_path;
use kas_domain::{
    CheckKind, MemoryKind, MemoryRecord, MemoryRecordId, NewRecord, Project, ProjectId,
    ProjectName, RuleCheck, RuleMeta, RuleScope, RuleSource, Sender,
};
use kas_store::Store;
use rusqlite::{Connection, params};
use time::OffsetDateTime;
use uuid::Uuid;

#[tokio::test]
async fn stored_rule_with_now_invalid_reference_still_loads() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("kas.db");
    let store = Store::open(&path).expect("store");
    let project = ProjectId::from_uuid(Uuid::from_u128(81));
    save_project(&store, project).await;
    let record = MemoryRecordId::from_uuid(Uuid::from_u128(82));
    save_rule(&store, record, project).await;
    let meta = RuleMeta::new(
        record,
        RuleScope::Project,
        RuleSource::User,
        None,
        Sender::User,
        Vec::new(),
    )
    .expect("meta");
    store.rules().save(&meta).await.expect("save");
    drop(store);

    let conn = Connection::open(&path).expect("reopen");
    conn.execute(
        "UPDATE rule_meta SET enforced_by = ?1 WHERE record_id = ?2",
        params![
            r#"[{"kind":"daemon","reference":"legacy-check"}]"#,
            record.to_string()
        ],
    )
    .expect("patch");
    drop(conn);

    let store = Store::open(&path).expect("reload");
    let loaded = store.rules().get(record).await.expect("load").expect("row");
    assert_eq!(
        loaded.enforced_by(),
        &[RuleCheck {
            kind: CheckKind::Daemon,
            reference: "legacy-check".into(),
        }]
    );
}

async fn save_project(store: &Store, id: ProjectId) {
    let mut project = Project::new(
        id,
        ProjectName::new("Load").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    project.set_root(abs_path("rule-load")).expect("root");
    store.projects().save(&project).await.expect("project");
}

async fn save_rule(store: &Store, id: MemoryRecordId, project: ProjectId) {
    let record = MemoryRecord::new(
        id,
        project,
        Sender::User,
        NewRecord {
            kind: MemoryKind::Rule,
            title: "Legacy rule".into(),
            body: "body".into(),
            tags: Vec::new(),
            links: Vec::new(),
        },
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("record");
    store.memory().save(&record).await.expect("record");
}
