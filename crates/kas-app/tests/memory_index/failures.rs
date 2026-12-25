//! A file the store refuses does not stop the rest of `refresh_index`.

use super::support::{blob, fixture, seed_alpha_beta, seed_duplicate_file, seed_file};
use kas_app::ports::CodeMapRepo;

#[tokio::test]
async fn refused_file_is_skipped_and_the_rest_is_indexed() {
    let fx = fixture().await;
    let (hash_a, hash_b) = seed_alpha_beta(&fx);
    let hash_bad = blob(7);
    seed_duplicate_file(&fx, "src/aaa_dup.rs", &hash_bad, "twice");
    fx.fakes.files.set_tracked(vec![
        ("src/aaa_dup.rs".into(), hash_bad),
        ("src/alpha.rs".into(), hash_a),
        ("src/beta.rs".into(), hash_b),
    ]);

    let report = fx.service.refresh_index(fx.project).await.expect("refresh");
    assert_eq!(report.files_failed, 1);
    assert_eq!(report.files_indexed, 2);

    let symbols = fx
        .fakes
        .code_map
        .symbols(fx.project, None, None, 10)
        .await
        .expect("symbols");
    let mut names: Vec<&str> = symbols.iter().map(|s| s.qualified.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, vec!["alpha", "beta"]);
    assert!(symbols.iter().all(|symbol| symbol.rank > 0.0), "re-ranked");
    let status = fx.service.status(fx.project).await.expect("status");
    assert!(
        status.last_indexed_at.is_some(),
        "run still counts as indexed"
    );
}

#[tokio::test]
async fn refused_file_is_retried_on_the_next_run() {
    let fx = fixture().await;
    let hash_bad = blob(7);
    seed_duplicate_file(&fx, "src/dup.rs", &hash_bad, "twice");
    fx.fakes
        .files
        .set_tracked(vec![("src/dup.rs".into(), hash_bad.clone())]);
    let first = fx.service.refresh_index(fx.project).await.expect("first");
    assert_eq!(first.files_failed, 1);

    seed_file(&fx, "src/dup.rs", &hash_bad, "once", "oncetoken");
    let second = fx.service.refresh_index(fx.project).await.expect("second");
    assert_eq!(second.files_failed, 0);
    assert_eq!(second.files_indexed, 1);
}
