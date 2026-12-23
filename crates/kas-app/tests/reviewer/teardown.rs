//! Dropping the service graph frees the services and the live sessions they own.

use super::fx::fixture;
use std::sync::Arc;

#[tokio::test]
async fn dropping_the_graph_frees_services_and_sessions() {
    let fx = fixture().await;
    let session = fx.connector.session(fx.worker).expect("live session");
    let connector = Arc::clone(&fx.connector);
    let baseline = Arc::strong_count(&session);
    assert!(baseline >= 3, "agents hold the session while alive");
    let agents = Arc::downgrade(&fx.agents);
    let reports = Arc::downgrade(&fx.reports);
    let reviewer = Arc::downgrade(&fx.reviewer);
    let review = Arc::downgrade(&fx.review);

    drop(fx);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    assert!(agents.upgrade().is_none(), "agent service leaked");
    assert!(reports.upgrade().is_none(), "report service leaked");
    assert!(reviewer.upgrade().is_none(), "reviewer service leaked");
    assert!(review.upgrade().is_none(), "review service leaked");
    assert_eq!(
        Arc::strong_count(&session),
        2,
        "only the test and the connector may keep the session"
    );
    drop(connector);
}
