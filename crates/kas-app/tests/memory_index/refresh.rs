//! Incremental `refresh_index` behaviour on fakes.

use super::support::{
    blob, chunk_keys, fixture, keyword_keys, memory_changed_count, seed_file, symbol_key,
    unknown_project,
};
use kas_app::AppError;
use kas_app::ports::CodeMapRepo;

#[tokio::test]
async fn first_refresh_indexes_supported_files() {
    let fx = fixture().await;
    let hash_a = blob(1);
    let hash_b = blob(2);
    let hash_png = blob(3);
    seed_file(&fx, "src/alpha.rs", &hash_a, "alpha", "alphatoken");
    seed_file(&fx, "src/beta.rs", &hash_b, "beta", "betatoken");
    fx.fakes.files.set_tracked(vec![
        ("src/alpha.rs".into(), hash_a),
        ("src/beta.rs".into(), blob(2)),
        ("assets/logo.png".into(), hash_png),
    ]);

    let report = fx.service.refresh_index(fx.project).await.expect("refresh");
    assert_eq!(report.files_indexed, 2);
    assert_eq!(report.files_removed, 0);
    assert_eq!(report.files_unchanged, 0);
    assert_eq!(report.symbols, 2);

    let hits = keyword_keys(&fx, "alphatoken").await;
    assert_eq!(hits.len(), 1);
    let status = fx.service.status(fx.project).await.expect("status");
    assert!(status.last_indexed_at.is_some());
    assert_eq!(status.files, 2);
    assert_eq!(status.symbols, 2);
}

#[tokio::test]
async fn second_refresh_with_same_blobs_is_unchanged() {
    let fx = fixture().await;
    let hash_a = blob(1);
    let hash_b = blob(2);
    seed_file(&fx, "src/alpha.rs", &hash_a, "alpha", "alphatoken");
    seed_file(&fx, "src/beta.rs", &hash_b, "beta", "betatoken");
    fx.fakes.files.set_tracked(vec![
        ("src/alpha.rs".into(), hash_a),
        ("src/beta.rs".into(), hash_b),
    ]);
    fx.service.refresh_index(fx.project).await.expect("first");
    let before = fx
        .fakes
        .code_map
        .symbols(fx.project, None, 10)
        .await
        .expect("symbols");

    let report = fx.service.refresh_index(fx.project).await.expect("second");
    assert_eq!(report.files_indexed, 0);
    assert_eq!(report.files_removed, 0);
    assert_eq!(report.files_unchanged, 2);
    assert_eq!(report.symbols, 0);

    let after = fx
        .fakes
        .code_map
        .symbols(fx.project, None, 10)
        .await
        .expect("symbols");
    assert_eq!(before.len(), after.len());
    for (left, right) in before.iter().zip(after.iter()) {
        assert!(left.rank > 0.0);
        assert!((left.rank - right.rank).abs() < f64::EPSILON);
    }
}

#[tokio::test]
async fn changed_blob_reindexes_and_replaces_chunks() {
    let fx = fixture().await;
    let first = blob(1);
    seed_file(&fx, "src/alpha.rs", &first, "alpha", "alphatoken");
    fx.fakes
        .files
        .set_tracked(vec![("src/alpha.rs".into(), first.clone())]);
    fx.service.refresh_index(fx.project).await.expect("first");
    let old_key = symbol_key(&first, "alpha");
    assert_eq!(
        chunk_keys(&fx, std::slice::from_ref(&old_key)).await,
        vec![old_key.clone()]
    );

    let next = blob(9);
    seed_file(&fx, "src/alpha.rs", &next, "renamed", "renamedtoken");
    fx.fakes
        .files
        .set_tracked(vec![("src/alpha.rs".into(), next.clone())]);
    let report = fx.service.refresh_index(fx.project).await.expect("changed");
    assert_eq!(report.files_indexed, 1);
    assert_eq!(report.files_unchanged, 0);

    let new_key = symbol_key(&next, "renamed");
    assert_eq!(chunk_keys(&fx, &[old_key]).await, Vec::<String>::new());
    assert_eq!(
        chunk_keys(&fx, std::slice::from_ref(&new_key)).await,
        vec![new_key]
    );
}

#[tokio::test]
async fn untracked_file_is_removed_with_its_chunks() {
    let fx = fixture().await;
    let hash_a = blob(1);
    let hash_b = blob(2);
    seed_file(&fx, "src/alpha.rs", &hash_a, "alpha", "alphatoken");
    seed_file(&fx, "src/beta.rs", &hash_b, "beta", "betatoken");
    fx.fakes.files.set_tracked(vec![
        ("src/alpha.rs".into(), hash_a.clone()),
        ("src/beta.rs".into(), hash_b.clone()),
    ]);
    fx.service.refresh_index(fx.project).await.expect("first");

    fx.fakes
        .files
        .set_tracked(vec![("src/alpha.rs".into(), hash_a)]);
    let report = fx.service.refresh_index(fx.project).await.expect("drop");
    assert_eq!(report.files_removed, 1);
    assert_eq!(report.files_unchanged, 1);

    let gone = symbol_key(&hash_b, "beta");
    assert_eq!(chunk_keys(&fx, &[gone]).await, Vec::<String>::new());
    assert_eq!(keyword_keys(&fx, "betatoken").await, Vec::<String>::new());
    let files = fx.fakes.code_map.files(fx.project).await.expect("files");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "src/alpha.rs");
}

#[tokio::test]
async fn binary_or_unreadable_file_is_skipped() {
    let fx = fixture().await;
    let hash_a = blob(1);
    fx.fakes
        .files
        .set_tracked(vec![("src/skip.rs".into(), hash_a)]);
    let report = fx.service.refresh_index(fx.project).await.expect("refresh");
    assert_eq!(report.files_indexed, 0);
    assert_eq!(report.symbols, 0);
    let files = fx.fakes.code_map.files(fx.project).await.expect("files");
    assert_eq!(files, Vec::<kas_domain::FileIndex>::new());
}

#[tokio::test]
async fn ranks_are_set_after_changes() {
    let fx = fixture().await;
    let hash_a = blob(1);
    let hash_b = blob(2);
    seed_file(&fx, "src/alpha.rs", &hash_a, "alpha", "alphatoken");
    seed_file(&fx, "src/beta.rs", &hash_b, "beta", "betatoken");
    fx.fakes.files.set_tracked(vec![
        ("src/alpha.rs".into(), hash_a),
        ("src/beta.rs".into(), hash_b),
    ]);
    fx.service.refresh_index(fx.project).await.expect("refresh");
    let symbols = fx
        .fakes
        .code_map
        .symbols(fx.project, None, 10)
        .await
        .expect("symbols");
    assert_eq!(symbols.len(), 2);
    assert!(symbols.iter().all(|symbol| symbol.rank > 0.0));
    assert!(symbols[0].rank >= symbols[1].rank);
}

#[tokio::test]
async fn unknown_project_is_not_found() {
    let fx = fixture().await;
    let err = fx
        .service
        .refresh_index(unknown_project())
        .await
        .expect_err("missing");
    assert!(matches!(
        err,
        AppError::NotFound {
            entity: "project",
            ..
        }
    ));
}

#[tokio::test]
async fn refresh_that_indexes_files_publishes_memory_changed() {
    let fx = fixture().await;
    let hash_a = blob(1);
    seed_file(&fx, "src/alpha.rs", &hash_a, "alpha", "alphatoken");
    fx.fakes
        .files
        .set_tracked(vec![("src/alpha.rs".into(), hash_a)]);
    fx.service.refresh_index(fx.project).await.expect("refresh");
    assert_eq!(memory_changed_count(&fx), 1);
}

#[tokio::test]
async fn unchanged_refresh_publishes_nothing() {
    let fx = fixture().await;
    let hash_a = blob(1);
    seed_file(&fx, "src/alpha.rs", &hash_a, "alpha", "alphatoken");
    fx.fakes
        .files
        .set_tracked(vec![("src/alpha.rs".into(), hash_a)]);
    fx.service.refresh_index(fx.project).await.expect("first");
    assert_eq!(memory_changed_count(&fx), 1);
    fx.service.refresh_index(fx.project).await.expect("second");
    assert_eq!(memory_changed_count(&fx), 1);
}
