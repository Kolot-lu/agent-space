//! Summary queue dedup and bound.

use super::support::fixture;

#[tokio::test]
async fn request_dedups_the_same_project_and_path() {
    let fx = fixture().await;
    fx.service.request_summary(fx.project, "src");
    fx.service.request_summary(fx.project, "src");
    assert_eq!(fx.service.pending_summaries().len(), 1);
}

#[tokio::test]
async fn bound_drops_the_oldest_pending_job() {
    let fx = fixture().await;
    for index in 0..257 {
        fx.service.request_summary(fx.project, &format!("p{index}"));
    }
    let pending = fx.service.pending_summaries();
    assert_eq!(pending.len(), 256);
    assert_eq!(pending[0].1, "p1");
    assert_eq!(pending[255].1, "p256");
}
