//! Fixture → latest migration suite and manual fixture regenerators.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::too_many_lines
)]

mod common;

use kas_app::{AgentRepo, MessageRepo, ProjectRepo, TaskRepo};
use kas_store::LATEST;

#[tokio::test]
async fn each_schema_fixture_migrates_to_latest_preserving_rows() {
    let fresh_master = common::normalized_master_of_fresh_db();
    for n in 1..=LATEST {
        let dir = tempfile::tempdir().expect("temp");
        let path = dir.path().join("fixture.db");
        common::load_fixture_sql(&path, n);
        let before_counts = common::table_counts(&path);
        let store = kas_store::open(&path).expect("migrate fixture");
        assert_eq!(common::pragma_version(&path), LATEST);
        assert_eq!(
            common::normalized_master(&path),
            fresh_master,
            "sqlite_master mismatch after migrating fixture v{n}"
        );
        let after_counts = common::table_counts(&path);
        for (table, count) in &before_counts {
            let after = after_counts.get(table).copied().unwrap_or(0);
            assert!(
                after >= *count,
                "v{n}: table {table} lost rows ({count} → {after})"
            );
        }
        let projects = store.projects().list().await.expect("projects");
        assert!(
            !projects.is_empty(),
            "v{n}: expected seeded project after migrate"
        );
        let project_id = projects[0].id();
        let _ = store
            .agents()
            .list_by_project(project_id)
            .await
            .expect("agents");
        let _ = store
            .tasks()
            .list_by_project(project_id)
            .await
            .expect("tasks");
        let _ = store
            .messages()
            .list_by_project(project_id, 50)
            .await
            .expect("messages");
    }
}

/// Regenerates `tests/fixtures/schema/v{LATEST}.sql` from a seeded latest DB.
///
/// Run: `cargo test -p kas-store generate_latest_schema_fixture -- --ignored --nocapture`
#[test]
#[ignore = "run manually before adding a new schema version"]
fn generate_latest_schema_fixture() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("seed.db");
    common::build_versioned_db(&path, LATEST);
    common::seed_representative_rows(&path, LATEST);
    let sql = common::dump_sql(&path);
    let out = common::fixture_path(LATEST);
    std::fs::create_dir_all(out.parent().expect("parent")).expect("mkdir");
    std::fs::write(&out, sql).expect("write fixture");
    println!("wrote {}", out.display());
}

/// One-shot helper to (re)write every `v1..v{LATEST}.sql` fixture.
#[test]
#[ignore = "run manually to refresh all schema fixtures"]
fn generate_all_schema_fixtures() {
    for n in 1..=LATEST {
        let dir = tempfile::tempdir().expect("temp");
        let path = dir.path().join("seed.db");
        common::build_versioned_db(&path, n);
        common::seed_representative_rows(&path, n);
        let sql = common::dump_sql(&path);
        let out = common::fixture_path(n);
        std::fs::create_dir_all(out.parent().expect("parent")).expect("mkdir");
        std::fs::write(&out, sql).expect("write");
        println!("wrote {}", out.display());
    }
}
