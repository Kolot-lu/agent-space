//! Shared helpers for question MCP tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::fixture::Fixture;
use super::http::call_coord_tool;

pub(crate) fn filed_id(text: &str) -> String {
    text.strip_prefix("question ")
        .and_then(|rest| rest.split_whitespace().next())
        .expect("filed id")
        .to_owned()
}

pub(crate) async fn wait_listed(fx: &Fixture, needle: &str) -> String {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        let listed = call_coord_tool(fx, "list_questions", "{}").await;
        if listed.contains(needle) {
            return listed;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "question never listed: {listed}"
        );
        tokio::task::yield_now().await;
    }
}
