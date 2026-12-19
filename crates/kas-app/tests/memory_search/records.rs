//! Remember, supersede and record isolation.

use super::support::{fact, fixture, memory_changed_count, query, remember_fact, save_project};
use kas_app::AppError;
use kas_domain::{RecordStatus, Sender};

#[tokio::test]
async fn superseded_record_is_not_returned_but_successor_is() {
    let fx = fixture().await;
    let original = fx
        .service
        .remember(
            fx.project,
            Sender::User,
            fact("Lock rule", "oldlock token lives here", None),
        )
        .await
        .expect("remember");
    let successor = fx
        .service
        .supersede(
            fx.project,
            original.id(),
            "newlock token lives here".into(),
            Sender::User,
        )
        .await
        .expect("supersede");
    let old_hits = fx
        .service
        .search(fx.project, query("oldlock"))
        .await
        .expect("old search");
    assert!(old_hits.hits.is_empty(), "{:?}", old_hits.hits);
    let new_hits = fx
        .service
        .search(fx.project, query("newlock"))
        .await
        .expect("new search");
    assert_eq!(new_hits.hits.len(), 1);
    assert_eq!(new_hits.hits[0].title, "Lock rule");
    let loaded = fx
        .service
        .record(fx.project, original.id())
        .await
        .expect("old record");
    assert_eq!(loaded.status(), RecordStatus::Superseded);
    assert_eq!(successor.supersedes(), Some(original.id()));
}

#[tokio::test]
async fn supersede_other_project_is_not_found() {
    let (fx, other, original) = owned_record_and_foreign_project("Other").await;
    let err = fx
        .service
        .supersede(other, original.id(), "stolen body".into(), Sender::User)
        .await
        .expect_err("cross project");
    assert!(matches!(err, AppError::NotFound { .. }));
}

#[tokio::test]
async fn record_from_other_project_is_not_found() {
    let (fx, other, original) = owned_record_and_foreign_project("Foreign").await;
    let err = fx
        .service
        .record(other, original.id())
        .await
        .expect_err("cross project");
    assert!(matches!(err, AppError::NotFound { .. }));
    remember_fact(&fx, "Keep", "still searchable after the miss", None).await;
}

async fn owned_record_and_foreign_project(
    foreign_name: &str,
) -> (
    super::support::Fixture,
    kas_domain::ProjectId,
    kas_domain::MemoryRecord,
) {
    let fx = fixture().await;
    let other = save_project(&fx.deps, foreign_name, false).await;
    let original = fx
        .service
        .remember(
            fx.project,
            Sender::User,
            fact("Owned", "belongs to the first project", None),
        )
        .await
        .expect("remember");
    (fx, other, original)
}

#[tokio::test]
async fn remember_publishes_memory_changed() {
    let fx = fixture().await;
    fx.service
        .remember(
            fx.project,
            Sender::User,
            fact("Note", "remember publishes an event", None),
        )
        .await
        .expect("remember");
    assert_eq!(memory_changed_count(&fx), 1);
}

#[tokio::test]
async fn supersede_publishes_memory_changed() {
    let fx = fixture().await;
    let original = fx
        .service
        .remember(
            fx.project,
            Sender::User,
            fact("Note", "original body", None),
        )
        .await
        .expect("remember");
    assert_eq!(memory_changed_count(&fx), 1);
    fx.service
        .supersede(
            fx.project,
            original.id(),
            "successor body".into(),
            Sender::User,
        )
        .await
        .expect("supersede");
    assert_eq!(memory_changed_count(&fx), 2);
}
