//! `embed_pending` queue behaviour on fakes.

use super::support::{blob, coverage, fixture, seed_file};
use kas_app::ports::EmbedderStatus;

async fn index_three(fx: &super::support::Fixture) {
    let hash_a = blob(1);
    let hash_b = blob(2);
    let hash_c = blob(3);
    seed_file(fx, "src/a.rs", &hash_a, "alpha", "alphatoken");
    seed_file(fx, "src/b.rs", &hash_b, "beta", "betatoken");
    seed_file(fx, "src/c.rs", &hash_c, "gamma", "gammatoken");
    fx.fakes.files.set_tracked(vec![
        ("src/a.rs".into(), hash_a),
        ("src/b.rs".into(), hash_b),
        ("src/c.rs".into(), hash_c),
    ]);
    fx.service.refresh_index(fx.project).await.expect("refresh");
}

#[tokio::test]
async fn embed_pending_stores_one_batch_and_reports_count() {
    let fx = fixture().await;
    index_three(&fx).await;
    assert_eq!(coverage(&fx).await, (0, 3));

    let first = fx
        .service
        .embed_pending(fx.project, 2)
        .await
        .expect("batch 2");
    assert_eq!(first, 2);
    assert_eq!(coverage(&fx).await, (2, 3));

    let second = fx
        .service
        .embed_pending(fx.project, 2)
        .await
        .expect("batch rest");
    assert_eq!(second, 1);
    assert_eq!(coverage(&fx).await, (3, 3));

    let third = fx
        .service
        .embed_pending(fx.project, 2)
        .await
        .expect("empty");
    assert_eq!(third, 0);
    assert_eq!(coverage(&fx).await, (3, 3));
}

#[tokio::test]
async fn embed_pending_disabled_embedder_does_nothing() {
    let fx = fixture().await;
    index_three(&fx).await;
    fx.fakes.embedder.set_status(EmbedderStatus::Disabled);
    let stored = fx
        .service
        .embed_pending(fx.project, 8)
        .await
        .expect("disabled");
    assert_eq!(stored, 0);
    assert_eq!(coverage(&fx).await, (0, 3));
}

#[tokio::test]
async fn embed_pending_same_text_is_not_reembedded_after_refresh() {
    let fx = fixture().await;
    index_three(&fx).await;
    let stored = fx
        .service
        .embed_pending(fx.project, 8)
        .await
        .expect("embed");
    assert_eq!(stored, 3);
    assert_eq!(coverage(&fx).await, (3, 3));

    let report = fx.service.refresh_index(fx.project).await.expect("same");
    assert_eq!(report.files_unchanged, 3);
    assert_eq!(report.files_indexed, 0);
    assert_eq!(coverage(&fx).await, (3, 3));
    let again = fx.service.embed_pending(fx.project, 8).await.expect("noop");
    assert_eq!(again, 0);
}
