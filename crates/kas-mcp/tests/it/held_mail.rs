//! Mail held by the hourly limit shows in the tool output.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::fixture::fixture;
use crate::common::http::{call_coord_tool, call_worker_tool};

#[tokio::test]
async fn held_delivery_is_named_to_the_sender_and_the_coordinator() {
    let fx = fixture("kas-mcp-held-mail").await;
    let send = format!(
        r#"{{"to":"{}","kind":"note","subject":"ping","body":"ping"}}"#,
        fx.coord_id
    );
    let mut last = String::new();
    for _ in 0..40 {
        last = call_worker_tool(&fx, "send_message", &send).await;
        if last.contains("held until") {
            break;
        }
    }
    assert!(last.contains("mail held until"), "{last}");

    let listed = call_coord_tool(&fx, "list_agents", "{}").await;
    assert!(listed.contains("mail held until"), "{listed}");
    let args = format!(r#"{{"agent":"{}"}}"#, fx.coord_id);
    let activity = call_coord_tool(&fx, "get_agent_activity", &args).await;
    assert!(activity.contains("mail held until"), "{activity}");
}
