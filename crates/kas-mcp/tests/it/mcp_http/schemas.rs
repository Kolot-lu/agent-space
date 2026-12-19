//! MCP HTTP tests: schemas.

use super::support::assert_tools_list_shape;
use crate::common::fixture::fixture;
use crate::common::http::{combined_router, router_for};
use kas_mcp::ToolsetKind;

#[tokio::test]
async fn coordinator_tools_list_has_unique_object_schemas() {
    let fx = fixture("kas-mcp-http-wt").await;
    assert_tools_list_shape(router_for(&fx, ToolsetKind::Coordinator), "tok-coord").await;
}

#[tokio::test]
async fn worker_tools_list_has_unique_object_schemas() {
    let fx = fixture("kas-mcp-http-wt").await;
    assert_tools_list_shape(router_for(&fx, ToolsetKind::Worker), "tok-worker").await;
}

#[tokio::test]
async fn combined_tools_list_has_unique_object_schemas() {
    let fx = fixture("kas-mcp-http-wt").await;
    assert_tools_list_shape(combined_router(&fx), "tok-coord").await;
}
