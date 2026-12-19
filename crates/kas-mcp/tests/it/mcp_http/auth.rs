//! MCP HTTP tests: auth.

use crate::common::fixture::fixture;
use crate::common::http::{post_json, post_ok, router_for, tool_names, tool_text};
use crate::common::{INIT_BODY, LIST_BODY};
use kas_mcp::ToolsetKind;

#[tokio::test]
async fn missing_token_is_401() {
    let fx = fixture("kas-mcp-http-wt").await;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let (status, _) = post_json(router, None, INIT_BODY).await;
    assert_eq!(status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn unknown_token_is_401() {
    let fx = fixture("kas-mcp-http-wt").await;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let (status, _) = post_json(router, Some("tok-eve"), INIT_BODY).await;
    assert_eq!(status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn coordinator_lists_tools_and_whoami() {
    let fx = fixture("kas-mcp-http-wt").await;
    let coord_id = fx.coord_id;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let _init = post_ok(router.clone(), "tok-coord", INIT_BODY).await;
    let listed = post_ok(router.clone(), "tok-coord", LIST_BODY).await;
    let names = tool_names(&listed);
    assert!(names.iter().any(|n| n == "spawn_agent"), "{names:?}");
    assert!(names.iter().any(|n| n == "list_agents"));
    assert!(names.iter().any(|n| n == "whoami"));
    let whoami = post_ok(
        router,
        "tok-coord",
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"whoami","arguments":{}}}"#,
    )
    .await;
    let text = tool_text(&whoami);
    assert!(text.contains(&coord_id.to_string()), "{text}");
    assert!(text.contains("toolset=coordinator"), "{text}");
}

#[tokio::test]
async fn worker_tools_list_omits_spawn_agent() {
    let fx = fixture("kas-mcp-http-wt").await;
    let router = router_for(&fx, ToolsetKind::Worker);
    let listed = post_ok(router, "tok-worker", LIST_BODY).await;
    let names = tool_names(&listed);
    assert!(!names.iter().any(|n| n == "spawn_agent"), "{names:?}");
    assert!(names.iter().any(|n| n == "get_my_task"));
}

#[tokio::test]
async fn list_agents_calls_through_fakes() {
    let fx = fixture("kas-mcp-http-wt").await;
    let worker_id = fx.worker_id;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let result = post_ok(
        router,
        "tok-coord",
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_agents","arguments":{}}}"#,
    )
    .await;
    let text = tool_text(&result);
    assert!(
        text.contains(&worker_id.to_string()) || text.contains("worker"),
        "{text}"
    );
}
