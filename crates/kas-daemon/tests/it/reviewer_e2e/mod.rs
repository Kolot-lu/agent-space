//! Daemon E2E: optional reviewer spawn, MCP submit and coordinator findings.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod boot;

use serde_json::json;

#[tokio::test]
async fn reviewer_on_worker_complete_then_submit_reaches_the_coordinator() {
    let mut session = boot::start().await;
    let worker = session.spawn_hand().await;
    session.finish_task(&worker).await;
    let reviewer = session.idle_reviewer().await;
    assert_eq!(reviewer.model.provider, "fake");
    let reviewer_token = session.echo_token(&reviewer).await;
    let submitted = crate::common::call_tool_ok(
        session.server.mcp_router.clone(),
        &reviewer_token,
        "submit_review",
        &json!({
            "verdict": "request_changes",
            "summary": "needs a test",
            "findings": [{ "severity": "major", "text": "missing assertion" }],
        }),
    )
    .await;
    assert!(submitted.contains("submitted"), "{submitted}");
    let inbox = crate::common::call_tool_ok(
        session.server.mcp_router.clone(),
        &session.coord,
        "read_inbox",
        &json!({}),
    )
    .await;
    assert!(
        inbox.contains("needs a test") || inbox.contains("missing assertion"),
        "{inbox}"
    );
    let _keep = (session.keep_data, session.keep_git);
}
