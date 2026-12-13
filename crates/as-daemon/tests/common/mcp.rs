//! Shared `/mcp` JSON-RPC request helpers for the `as-daemon` integration tests: every test
//! here sends `initialize` then exactly one `tools/call`, so [`call_tool`] bundles both in one
//! request instead of each test file building its own HTTP request and JSON-RPC envelope.

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

async fn mcp_call(router: axum::Router, token: &str, body: Value) -> (StatusCode, Value) {
    let request = Request::builder()
        .method("POST")
        .uri("http://127.0.0.1/mcp")
        .header(header::HOST, "127.0.0.1")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(body.to_string()))
        .expect("build mcp request");
    let response = router.oneshot(request).await.expect("mcp oneshot");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("collect mcp body")
        .to_bytes();
    let value = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
    (status, value)
}

fn mcp_init_body() -> Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "as-daemon-test", "version": "1.0"},
        },
    })
}

fn tools_call_body(name: &str, arguments: &Value) -> Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {"name": name, "arguments": arguments},
    })
}

/// Sends `initialize` then one `tools/call` for `name`/`arguments` over `/mcp` as `token`,
/// without asserting the outcome — callers decide whether the call is expected to succeed or
/// be refused. The `initialize` response itself is discarded; it only exists to ready the MCP
/// session for the tool call.
pub(crate) async fn call_tool(
    router: axum::Router,
    token: &str,
    name: &str,
    arguments: &Value,
) -> (StatusCode, Value) {
    let _ = mcp_call(router.clone(), token, mcp_init_body()).await;
    mcp_call(router, token, tools_call_body(name, arguments)).await
}

/// Extracts the concatenated `text` blocks from a `tools/call` response's `result.content`.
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
