//! Onboarding findings persistence: changeset cascade and env-value hygiene.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::{ChangesetRepo, OnboardingRepo, ProjectRepo};
use kas_domain::test_support::abs_path;
use kas_domain::{
    AutonomyPolicy, ChangeAuthor, ChangeKind, Changeset, ChangesetId, Project, ProjectId,
    ProjectName, RepoFindings, RepoId, parse_dotenv,
};
use kas_store::Store;
use rusqlite::Connection;
use std::fs;
use std::path::Path;
use time::OffsetDateTime;
use uuid::Uuid;

const SECRET: &str = "stored-env-value-must-not-leak";

#[tokio::test]
async fn changeset_delete_cascades_findings() {
    let folder = tempfile::Builder::new()
        .prefix("onb-cascade-")
        .tempdir()
        .expect("folder");
    let db_file = folder.path().join("onboarding.sqlite");
    let store = Store::open(&db_file).expect("open db");
    let (project, sheet) = seed(&store, 91).await;
    store
        .onboarding()
        .save(
            sheet.id(),
            project,
            OffsetDateTime::UNIX_EPOCH,
            &keyed_findings(
                abs_path("onboarding-store-sample").as_path(),
                &["KEEP".into()],
                0,
            ),
        )
        .await
        .expect("save");
    let conn = Connection::open(&db_file).expect("sqlite");
    conn.pragma_update(None, "foreign_keys", true).expect("fk");
    conn.execute(
        "DELETE FROM changesets WHERE id = ?1",
        [sheet.id().to_string()],
    )
    .expect("delete changeset");
    drop(conn);
    let loaded = store.onboarding().get(sheet.id()).await.expect("get");
    assert_eq!(loaded, None);
}

#[tokio::test]
async fn stored_findings_json_keeps_env_keys_without_values() {
    let folder = tempfile::Builder::new()
        .prefix("onb-env-")
        .tempdir()
        .expect("folder");
    let repo_root = folder.path().join("repo");
    fs::create_dir_all(&repo_root).expect("repo");
    fs::write(repo_root.join(".env"), format!("API_TOKEN={SECRET}\n")).expect("env");
    let parsed = parse_dotenv(&fs::read_to_string(repo_root.join(".env")).expect("read"));
    let keys: Vec<String> = parsed.entries.iter().map(|(key, _)| key.clone()).collect();
    let db_file = folder.path().join("onboarding.sqlite");
    let store = Store::open(&db_file).expect("open db");
    let (project, sheet) = seed(&store, 92).await;
    let findings = keyed_findings(&repo_root, &keys, parsed.skipped_lines);
    store
        .onboarding()
        .save(sheet.id(), project, OffsetDateTime::UNIX_EPOCH, &findings)
        .await
        .expect("save");
    let conn = Connection::open(&db_file).expect("sqlite");
    let payload: String = conn
        .query_row(
            "SELECT payload FROM onboarding_findings WHERE changeset_id = ?1",
            [sheet.id().to_string()],
            |row| row.get(0),
        )
        .expect("payload");
    assert!(payload.contains("API_TOKEN"));
    assert!(!payload.contains(SECRET));
}

async fn seed(store: &Store, n: u128) -> (ProjectId, Changeset) {
    let project = ProjectId::from_uuid(Uuid::from_u128(n));
    let mut entity = Project::new(
        project,
        ProjectName::new(format!("Onb{n}")).expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    entity
        .set_root(abs_path(format!("onboarding-store-{n}")))
        .expect("root");
    store.projects().save(&entity).await.expect("project");
    let sheet = Changeset::new(
        ChangesetId::from_uuid(Uuid::from_u128(n + 10)),
        project,
        ChangeAuthor::User,
        "onboard".into(),
        vec![ChangeKind::StartIndexing],
        &AutonomyPolicy::new_default(),
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("changeset");
    store.changesets().save(&sheet).await.expect("changeset");
    (project, sheet)
}

fn keyed_findings(root: &Path, keys: &[String], skipped: usize) -> Vec<(RepoId, RepoFindings)> {
    let row = serde_json::json!([
        Uuid::from_u128(201).to_string(),
        {
            "root": root,
            "git": null,
            "stack": [],
            "rule_files": [],
            "env_files": [{
                "path": ".env",
                "env": "default",
                "example": false,
                "keys": keys,
                "skipped_lines": skipped,
            }],
            "mcp_configs": [],
            "skills": [],
            "plan_files": [],
            "commands": [],
            "truncated": false,
        }
    ]);
    vec![serde_json::from_value(row).expect("findings row")]
}
