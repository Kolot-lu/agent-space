//! Hybrid and keyword memory search.

use super::support::{embed_project_chunks, fact, fixture, query, remember_fact};
use kas_app::AppError;
use kas_app::ports::EmbedderStatus;
use kas_domain::{SearchMode, Sender};

#[tokio::test]
async fn remember_then_keyword_search_finds_it_immediately() {
    let fx = fixture().await;
    remember_fact(&fx, "Index lock", "the indexer holds a write lock", None).await;
    let results = fx
        .service
        .search(fx.project, query("indexer write"))
        .await
        .expect("search");
    assert_eq!(results.mode, SearchMode::KeywordOnly);
    assert_eq!(results.hits.len(), 1);
    assert_eq!(results.hits[0].title, "Index lock");
}

#[tokio::test]
async fn hybrid_when_vectors_exist() {
    let fx = fixture().await;
    remember_fact(&fx, "Hybrid fact", "vectors are stored for this body", None).await;
    embed_project_chunks(&fx).await;
    let results = fx
        .service
        .search(fx.project, query("vectors stored"))
        .await
        .expect("search");
    assert_eq!(results.mode, SearchMode::Hybrid);
    assert_eq!(results.hits[0].title, "Hybrid fact");
}

#[tokio::test]
async fn not_ready_embedder_never_embeds_query() {
    let fx = fixture().await;
    remember_fact(&fx, "Offline fact", "keyword still finds this body", None).await;
    embed_project_chunks(&fx).await;
    fx.fakes.embedder.set_status(EmbedderStatus::NotDownloaded);
    let results = fx
        .service
        .search(fx.project, query("keyword finds"))
        .await
        .expect("search");
    assert_eq!(results.mode, SearchMode::KeywordOnly);
    assert_eq!(results.hits[0].title, "Offline fact");
}

#[tokio::test]
async fn blank_query_is_validation_error() {
    let fx = fixture().await;
    let err = fx
        .service
        .search(fx.project, query("   "))
        .await
        .expect_err("blank");
    assert!(matches!(err, AppError::Validation(_)));
}

#[tokio::test]
async fn path_boost_ranks_matching_path_first() {
    let fx = fixture().await;
    fx.service
        .remember(
            fx.project,
            Sender::User,
            fact("Outside", "boostme shared token", Some("src/lib.rs")),
        )
        .await
        .expect("outside");
    fx.service
        .remember(
            fx.project,
            Sender::User,
            fact(
                "Under",
                "boostme shared token",
                Some("crates/kas-app/src/lib.rs"),
            ),
        )
        .await
        .expect("under");
    let mut request = query("boostme");
    request.path = Some("crates/kas-app".into());
    let results = fx
        .service
        .search(fx.project, request)
        .await
        .expect("search");
    assert_eq!(results.hits[0].title, "Under");
    assert_eq!(results.hits[1].title, "Outside");
}

#[tokio::test]
async fn limit_is_clamped() {
    let fx = fixture().await;
    for index in 0..51 {
        remember_fact(
            &fx,
            &format!("Limit {index}"),
            "clampneedle unique body",
            None,
        )
        .await;
    }
    let mut over = query("clampneedle");
    over.limit = 100;
    let many = fx.service.search(fx.project, over).await.expect("over");
    assert_eq!(many.hits.len(), 50);

    let mut under = query("clampneedle");
    under.limit = 0;
    let one = fx.service.search(fx.project, under).await.expect("under");
    assert_eq!(one.hits.len(), 1);
}

#[tokio::test]
async fn snippet_is_cut_at_char_boundary() {
    let fx = fixture().await;
    let body = format!("cyrneedle {}", "я".repeat(301));
    remember_fact(&fx, "Cyrillic", &body, None).await;
    let results = fx
        .service
        .search(fx.project, query("cyrneedle"))
        .await
        .expect("search");
    let snippet = &results.hits[0].snippet;
    assert!(snippet.chars().count() <= 300);
    assert!(snippet.ends_with('…'));
    assert!(snippet.is_char_boundary(snippet.len()));
}
