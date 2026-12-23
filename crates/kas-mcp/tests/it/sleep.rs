//! `sleep_agent`: closes an idle worker's session; `send_input` wakes it.

#![allow(clippy::expect_used, clippy::panic)]

use crate::common::fixture::fixture;
use crate::common::http::call_coord_tool;
use kas_app::ProjectScope;
use kas_domain::AgentStatus;

#[tokio::test]
async fn sleep_agent_closes_the_session_and_send_input_wakes_it() {
    let fx = fixture("kas-mcp-sleep").await;
    let agent = format!(r#"{{"agent":"{}"}}"#, fx.worker_id);

    let text = call_coord_tool(&fx, "sleep_agent", &agent).await;
    assert!(text.starts_with("put to sleep"), "unexpected: {text}");
    let status = fx
        .agents
        .get(ProjectScope::Owner, fx.worker_id)
        .await
        .expect("get")
        .status()
        .clone();
    assert_eq!(status, AgentStatus::Asleep);

    let activity = call_coord_tool(&fx, "get_agent_activity", &agent).await;
    assert!(
        activity.contains("status=asleep (wakes on next message)"),
        "unexpected: {activity}"
    );

    let again = call_coord_tool(&fx, "sleep_agent", &agent).await;
    assert!(again.starts_with("error:"), "asleep twice: {again}");

    let input = format!(r#"{{"agent":"{}","text":"next step"}}"#, fx.worker_id);
    let sent = call_coord_tool(&fx, "send_input", &input).await;
    assert!(sent.starts_with("input sent"), "unexpected: {sent}");
    let woken = fx
        .agents
        .get(ProjectScope::Owner, fx.worker_id)
        .await
        .expect("get");
    assert_ne!(woken.status(), &AgentStatus::Asleep);
}
