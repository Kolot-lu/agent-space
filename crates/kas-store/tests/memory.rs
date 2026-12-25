//! Extra SQLite checks for memory storage beyond the shared port suites.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use kas_app::ProjectRepo;
use kas_app::ports::{EmbedModel, MemoryRepo, RecordFilter, SearchIndex, SummaryRepo};
use kas_domain::test_support::abs_path;
use kas_domain::{Chunk, ChunkSource, MemoryRecordId, Project, ProjectId, ProjectName, SearchKind};
use kas_store::Store;
use time::OffsetDateTime;
use uuid::Uuid;

#[tokio::test]
async fn fts_query_sanitising_accepts_syntax_and_russian() {
    let store = open_with_project(61, "Fts").await;
    let project = ProjectId::from_uuid(Uuid::from_u128(61));
    let index = store.search_index();
    index
        .upsert_chunks(
            project,
            &[
                record_chunk("sql-foo", SearchKind::Fact, "foo title", "bar body"),
                record_chunk("sql-ru", SearchKind::Fact, "привет", "мир заметок"),
            ],
        )
        .await
        .expect("upsert");

    let syntax = index
        .keyword(project, "foo AND (bar", &[], 10)
        .await
        .expect("sanitised MATCH");
    assert!(syntax.iter().any(|key| key == "sql-foo"));

    let russian = index
        .keyword(project, "привет мир", &[], 10)
        .await
        .expect("russian MATCH");
    assert_eq!(russian, ["sql-ru".to_string()]);
}

#[tokio::test]
async fn knn_returns_exact_vector_and_respects_kinds_and_projects() {
    let store = Store::open_in_memory().expect("store");
    let home = save_project(&store, 71, "VecA").await;
    let away = save_project(&store, 72, "VecB").await;
    let model = two_dim_model();
    let index = store.search_index();
    index
        .upsert_chunks(
            home,
            &[
                record_chunk("home-fact", SearchKind::Fact, "alpha", "alpha"),
                record_chunk("home-decision", SearchKind::Decision, "beta", "beta"),
            ],
        )
        .await
        .expect("home chunks");
    index
        .upsert_chunks(
            away,
            &[record_chunk(
                "away-fact",
                SearchKind::Fact,
                "alpha",
                "alpha",
            )],
        )
        .await
        .expect("away chunks");
    index
        .store_vectors(
            home,
            &model,
            &[
                ("home-decision".into(), vec![0.0, 1.0]),
                ("home-fact".into(), vec![1.0, 0.0]),
            ],
        )
        .await
        .expect("home vectors");
    index
        .store_vectors(away, &model, &[("away-fact".into(), vec![1.0, 0.0])])
        .await
        .expect("away vectors");

    let nearest = index
        .nearest(home, &model, &[1.0, 0.0], &[], 10)
        .await
        .expect("nearest");
    assert_eq!(nearest.first().map(String::as_str), Some("home-fact"));
    assert!(!nearest.iter().any(|key| key == "away-fact"));

    let kinds = index
        .nearest(home, &model, &[1.0, 0.0], &[SearchKind::Decision], 10)
        .await
        .expect("kinds");
    assert_eq!(kinds, ["home-decision".to_string()]);

    let bad = index
        .nearest(home, &model, &[1.0], &[], 10)
        .await
        .expect_err("dim");
    assert!(matches!(bad, kas_app::AppError::Validation(_)));
}

#[tokio::test]
async fn changing_chunk_text_makes_it_unembedded() {
    let store = open_with_project(81, "Reembed").await;
    let project = ProjectId::from_uuid(Uuid::from_u128(81));
    let model = two_dim_model();
    let index = store.search_index();
    index
        .upsert_chunks(
            project,
            &[record_chunk(
                "reembed",
                SearchKind::Learning,
                "note",
                "first",
            )],
        )
        .await
        .expect("upsert");
    index
        .store_vectors(project, &model, &[("reembed".into(), vec![0.5, 0.5])])
        .await
        .expect("vector");
    assert_eq!(index.coverage(project, &model).await.expect("cov"), (1, 1));

    index
        .upsert_chunks(
            project,
            &[record_chunk(
                "reembed",
                SearchKind::Learning,
                "note",
                "second",
            )],
        )
        .await
        .expect("changed");
    let pending = index
        .unembedded(project, &model, 10)
        .await
        .expect("unembedded");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].text, "second");
}

#[tokio::test]
async fn vectors_from_the_previous_default_model_count_as_unembedded() {
    let store = open_with_project(82, "ModelSwitch").await;
    let project = ProjectId::from_uuid(Uuid::from_u128(82));
    let previous = EmbedModel {
        id: "embeddinggemma-300m".into(),
        dim: 768,
    };
    let current = EmbedModel {
        id: "embeddinggemma-300m-q4".into(),
        dim: 768,
    };
    let index = store.search_index();
    index
        .upsert_chunks(
            project,
            &[record_chunk("switch", SearchKind::Learning, "note", "body")],
        )
        .await
        .expect("upsert");
    index
        .store_vectors(project, &previous, &[("switch".into(), vec![0.1; 768])])
        .await
        .expect("vector");
    assert_eq!(
        index.coverage(project, &previous).await.expect("old"),
        (1, 1)
    );

    assert_eq!(
        index.coverage(project, &current).await.expect("new"),
        (0, 1)
    );
    let pending = index
        .unembedded(project, &current, 10)
        .await
        .expect("unembedded");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].key, "switch");
}

#[tokio::test]
async fn v12_fixture_migrates_to_v13_keeping_old_rows() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("fixture.db");
    common::load_fixture_sql(&path, 12);
    let before = common::table_counts(&path);
    let store = kas_store::open(&path).expect("migrate");
    assert_eq!(common::pragma_version(&path), kas_store::LATEST);
    let after = common::table_counts(&path);
    for (table, count) in &before {
        assert!(
            after.get(table).copied().unwrap_or(0) >= *count,
            "table {table} lost rows"
        );
    }
    let projects = store.projects().list().await.expect("projects");
    assert_ne!(projects.len(), 0);
    let _ = store
        .memory()
        .list(
            projects[0].id(),
            &RecordFilter {
                kinds: Vec::new(),
                statuses: Vec::new(),
                tag: None,
                path_prefix: None,
                limit: 10,
            },
        )
        .await
        .expect("memory");
    let _ = store
        .summaries()
        .get(
            projects[0].id(),
            projects[0].primary_repo().expect("repo").id(),
            "",
        )
        .await
        .expect("summary");
}

async fn open_with_project(n: u128, name: &str) -> Store {
    let store = Store::open_in_memory().expect("store");
    save_project(&store, n, name).await;
    store
}

async fn save_project(store: &Store, n: u128, name: &str) -> ProjectId {
    let id = ProjectId::from_uuid(Uuid::from_u128(n));
    let mut project = Project::new(
        id,
        ProjectName::new(name).expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    project
        .set_root(abs_path(format!("memory-{n}")))
        .expect("root");
    store.projects().save(&project).await.expect("project");
    id
}

fn two_dim_model() -> EmbedModel {
    EmbedModel {
        id: "sqlite-knn".into(),
        dim: 2,
    }
}

fn record_chunk(key: &str, kind: SearchKind, title: &str, text: &str) -> Chunk {
    Chunk {
        key: key.into(),
        kind,
        source: ChunkSource::Record(MemoryRecordId::from_uuid(Uuid::from_u128(19))),
        path: Some("notes.md".into()),
        repo: None,
        title: title.into(),
        text: text.into(),
    }
}
