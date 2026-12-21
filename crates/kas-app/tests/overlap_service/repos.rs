//! Multi-repo overlap: declared paths and live diffs from every checkout.

use super::support::{
    add_second_repo, fixture, inplace_pair, seed_inplace, seed_two_checkout_worker, set_live,
    started_task,
};

async fn declared_pair(left_files: &[&str], right_files: &[&str]) -> Vec<kas_app::Overlap> {
    let fx = fixture().await;
    add_second_repo(&fx).await;
    let left = seed_inplace(&fx, "ann").await;
    let right = seed_inplace(&fx, "bob").await;
    started_task(&fx, "Alpha", left_files, left.id()).await;
    started_task(&fx, "Beta", right_files, right.id()).await;
    fx.service.overlaps(fx.project).await.expect("overlaps")
}

#[tokio::test]
async fn same_path_in_two_repos_is_not_an_overlap() {
    let overlaps = declared_pair(&["backend:src/lib.rs"], &["frontend:src/lib.rs"]).await;
    assert_eq!(overlaps, Vec::new());
}

#[tokio::test]
async fn same_repo_path_overlaps_with_prefix_when_two_repos() {
    let overlaps = declared_pair(&["backend:src/lib.rs"], &["backend:src/lib.rs"]).await;
    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].paths, vec!["backend:src/lib.rs".to_owned()]);
}

#[tokio::test]
async fn one_repo_overlap_text_has_no_prefix() {
    let fx = fixture().await;
    inplace_pair(&fx, "src/lib.rs").await;
    let overlaps = fx.service.overlaps(fx.project).await.expect("overlaps");
    assert_eq!(overlaps[0].paths, vec!["src/lib.rs".to_owned()]);
}

#[tokio::test]
async fn live_diff_in_second_checkout_overlaps() {
    let fx = fixture().await;
    add_second_repo(&fx).await;
    let left = seed_two_checkout_worker(&fx, "ann", "/wt-a", "/wt-a-front").await;
    let right = seed_two_checkout_worker(&fx, "bob", "/wt-b", "/wt-b-front").await;
    set_live(&fx, "/wt-a-front", &["src/app.ts"]);
    set_live(&fx, "/wt-b-front", &["src/app.ts"]);
    started_task(&fx, "Alpha", &[], left.id()).await;
    started_task(&fx, "Beta", &[], right.id()).await;
    let overlaps = fx.service.overlaps(fx.project).await.expect("overlaps");
    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].paths, vec!["frontend:src/app.ts".to_owned()]);
}
