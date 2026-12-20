//! Coordinator `post_status` writes a project-feed line.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::fixture::fixture;
use super::common::http::call_coord_tool;

#[tokio::test]
async fn post_status_returns_posted() {
    let fx = fixture("kas-mcp-reports-wt").await;
    let posted = call_coord_tool(&fx, "post_status", r#"{"text":"phase one done"}"#).await;
    assert_eq!(posted, "posted");
    let reports = fx.app.reports().expect("reports");
    let feed = reports
        .list_feed(fx.project_id, None, 10)
        .await
        .expect("feed");
    assert_eq!(feed.len(), 1);
    assert_eq!(feed[0].text(), "phase one done");
}
