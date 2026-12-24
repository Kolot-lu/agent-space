//! HTTP helpers for MCP integration tests.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

use super::fixture::Fixture;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use kas_mcp::{McpSurface, ToolsetKind};
use rmcp::transport::StreamableHttpServerConfig;
use serde_json::Value;
use std::sync::Arc;
use tower::ServiceExt;

pub(crate) fn json_config() -> StreamableHttpServerConfig {
    StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_sse_keep_alive(None)
}

pub(crate) fn router_for(fx: &Fixture, kind: ToolsetKind) -> axum::Router {
    McpSurface::new(Arc::clone(&fx.tokens), fx.app.clone())
        .with_config(json_config())
        .into_router_for(kind)
}

pub(crate) fn combined_router(fx: &Fixture) -> axum::Router {
    McpSurface::new(Arc::clone(&fx.tokens), fx.app.clone())
        .with_config(json_config())
        .into_router()
}

pub(crate) async fn post_ok(router: axum::Router, token: &str, body: &str) -> Value {
    let (status, value) = post_json(router, Some(token), body).await;
    assert_eq!(status, StatusCode::OK, "{value}");
    value
}

pub(crate) async fn post_json(
    router: axum::Router,
    token: Option<&str>,
    body: &str,
) -> (StatusCode, Value) {
    post_json_at(router, token, body, "/mcp", true).await
}

pub(crate) async fn post_json_at(
    router: axum::Router,
    token: Option<&str>,
    body: &str,
    path: &str,
    accept_stream: bool,
) -> (StatusCode, Value) {
    let uri = format!("http://127.0.0.1{path}");
    let mut builder = Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::HOST, "127.0.0.1")
        .header(header::CONTENT_TYPE, "application/json");
    if accept_stream {
        builder = builder.header(header::ACCEPT, "application/json, text/event-stream");
    }
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let request = builder.body(Body::from(body.to_owned())).unwrap();
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or(Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    (status, value)
}

pub(crate) fn tool_names(response: &Value) -> Vec<String> {
    response
        .pointer("/result/tools")
        .and_then(|tools| tools.as_array())
        .map_or_default(|tools| {
            tools
                .iter()
                .filter_map(|tool| tool.get("name")?.as_str().map(str::to_owned))
                .collect()
        })
}

pub(crate) fn tool_text(response: &Value) -> String {
    response
        .pointer("/result/content")
        .and_then(|content| content.as_array())
        .into_iter()
        .flatten()
        .filter_map(|block| block.get("text")?.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Calls a coordinator tool and returns concatenated text content.
pub(crate) async fn call_coord_tool(fx: &Fixture, name: &str, args: &str) -> String {
    call_tool_as(fx, ToolsetKind::Coordinator, "tok-coord", name, args).await
}

/// Calls a worker tool and returns concatenated text content.
pub(crate) async fn call_worker_tool(fx: &Fixture, name: &str, args: &str) -> String {
    call_tool_as(fx, ToolsetKind::Worker, "tok-worker", name, args).await
}

/// Calls a coordinator tool with a worker token on the combined router.
pub(crate) async fn call_combined_as_worker(fx: &Fixture, name: &str, args: &str) -> String {
    let value = post_ok(
        combined_router(fx),
        "tok-worker",
        &tool_call_body(name, args),
    )
    .await;
    match tool_text(&value) {
        text if text.is_empty() => value.to_string(),
        text => text,
    }
}

pub(crate) fn tool_call_body(name: &str, args: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{{"name":"{name}","arguments":{args}}}}}"#
    )
}

pub(crate) async fn call_tool_as(
    fx: &Fixture,
    kind: ToolsetKind,
    token: &str,
    name: &str,
    args: &str,
) -> String {
    tool_text(&post_ok(router_for(fx, kind), token, &tool_call_body(name, args)).await)
}

/// Finds a tool's `inputSchema` (and top-level description) from a tools/list response.
pub(crate) fn tool_schema<'a>(listed: &'a Value, name: &str) -> Option<&'a Value> {
    tools_array(listed)
        .iter()
        .find(|tool| tool.get("name").and_then(Value::as_str) == Some(name))
}

pub(crate) fn tools_array(response: &Value) -> &[Value] {
    response
        .pointer("/result/tools")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}
