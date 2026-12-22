//! Shared `/mcp` JSON-RPC helpers for the `kas-daemon` integration tests.

use super::server::RelayServer;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode, header};
use http_body_util::BodyExt;
use kas_domain::{AgentId, ProjectId};
use kas_mcp::{McpCaller, ToolsetKind};
use kas_protocol::{Event, ServerMessage};
use serde_json::Value;
use std::str::FromStr;
use std::time::Duration;
use tower::ServiceExt;

struct McpHttpResponse {
    status: StatusCode,
    session_id: Option<String>,
    value: Value,
}

async fn mcp_call(
    router: axum::Router,
    token: &str,
    body: Value,
    session_id: Option<&str>,
) -> McpHttpResponse {
    let auth = format!("Bearer {token}");
    let mut builder = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header(header::AUTHORIZATION, &auth)
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::HOST, "127.0.0.1");
    if let Some(session_id) = session_id {
        builder = builder.header("mcp-session-id", session_id);
    }
    let mut request = builder
        .body(Body::from(body.to_string()))
        .expect("build mcp request");
    // In-process calls have no socket; present a loopback peer like a local agent.
    request
        .extensions_mut()
        .insert(axum::extract::ConnectInfo(std::net::SocketAddr::from((
            [127, 0, 0, 1],
            40_000,
        ))));
    let response = router.oneshot(request).await.expect("mcp oneshot");
    let status = response.status();
    let session_id = session_id_from_headers(response.headers());
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("collect mcp body")
        .to_bytes();
    let value = parse_mcp_body(&bytes);
    McpHttpResponse {
        status,
        session_id,
        value,
    }
}

fn session_id_from_headers(headers: &HeaderMap) -> Option<String> {
    headers
        .get("mcp-session-id")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// Parses a JSON body or the first `data:` payload from an SSE stream.
fn parse_mcp_body(bytes: &[u8]) -> Value {
    if let Ok(value) = serde_json::from_slice(bytes) {
        return value;
    }
    let text = String::from_utf8_lossy(bytes);
    for line in text.lines() {
        let Some(data) = line.strip_prefix("data:") else {
            continue;
        };
        let data = data.trim();
        if data.is_empty() || data == "[DONE]" {
            continue;
        }
        if let Ok(value) = serde_json::from_str::<Value>(data) {
            return value;
        }
    }
    Value::String(text.into_owned())
}

fn mcp_init_body() -> Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "kas-daemon-test", "version": "1.0"},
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

fn tools_list_body() -> Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list",
        "params": {},
    })
}

/// Sends `initialize` then one `tools/call` for `name`/`arguments` over `/mcp` as `token`.
///
/// Forwards the `Mcp-Session-Id` from `initialize` (required by legacy streamable HTTP).
pub(crate) async fn call_tool(
    router: axum::Router,
    token: &str,
    name: &str,
    arguments: &Value,
) -> (StatusCode, Value) {
    let init = mcp_call(router.clone(), token, mcp_init_body(), None).await;
    let session = init.session_id.as_deref();
    let call = mcp_call(router, token, tools_call_body(name, arguments), session).await;
    (call.status, call.value)
}

/// Initializes the MCP session and returns the issued `Mcp-Session-Id`.
pub(crate) async fn initialize_session(
    router: axum::Router,
    token: &str,
) -> (StatusCode, Option<String>, Value) {
    let init = mcp_call(router, token, mcp_init_body(), None).await;
    (init.status, init.session_id, init.value)
}

/// `tools/list` using an already-issued session id (Claude Code's follow-up shape).
pub(crate) async fn list_tools(
    router: axum::Router,
    token: &str,
    session_id: Option<&str>,
) -> (StatusCode, Value) {
    let listed = mcp_call(router, token, tools_list_body(), session_id).await;
    (listed.status, listed.value)
}

/// Concatenated `text` blocks from a `tools/call` response's `result.content`.
pub(crate) fn tool_text(response: &Value) -> String {
    response
        .pointer("/result/content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|block| block.get("text")?.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Value after `key=` up to the next whitespace in a one-line tool result.
pub(crate) fn field_after(text: &str, key: &str) -> String {
    let marker = format!("{key}=");
    let start = text
        .find(&marker)
        .unwrap_or_else(|| panic!("missing {key}= in: {text}"))
        + marker.len();
    text[start..]
        .split_whitespace()
        .next()
        .unwrap_or_else(|| panic!("empty {key}= in: {text}"))
        .to_owned()
}

/// Calls an MCP tool and asserts HTTP 200 with no JSON-RPC or tool-level error.
pub(crate) async fn call_tool_ok(
    router: axum::Router,
    token: &str,
    name: &str,
    arguments: &Value,
) -> String {
    let (status, response) = call_tool(router, token, name, arguments).await;
    assert_eq!(status, StatusCode::OK, "{name} http: {response}");
    assert!(
        response.get("error").is_none(),
        "{name} json-rpc error: {response}"
    );
    assert_ne!(
        response.pointer("/result/isError").and_then(Value::as_bool),
        Some(true),
        "{name} tool error: {response}"
    );
    tool_text(&response)
}

/// Registers an MCP bearer for `project_id` under `token`.
pub(crate) fn insert_mcp_token(
    relay: &RelayServer,
    token: &str,
    project_id: &kas_protocol::ProjectId,
    agent_id: &str,
    toolset: ToolsetKind,
) {
    let domain_project = ProjectId::from_str(project_id.as_str()).expect("project id");
    relay
        .mcp_tokens
        .insert(
            token,
            McpCaller {
                agent_id: AgentId::from_str(agent_id).expect("agent id"),
                project_id: domain_project,
                toolset,
            },
        )
        .expect("insert mcp token");
}

/// Registers a coordinator MCP bearer for `project_id` under `token`.
pub(crate) fn insert_coordinator_token(
    relay: &RelayServer,
    token: &str,
    project_id: &kas_protocol::ProjectId,
    agent_id: &str,
) {
    insert_mcp_token(relay, token, project_id, agent_id, ToolsetKind::Coordinator);
}

/// Polls `/ui` until `predicate` matches an event, or `timeout` elapses.
pub(crate) async fn await_event(
    ws: &mut kas_server::testing::WsStream,
    timeout: Duration,
    mut predicate: impl FnMut(&Event) -> bool,
) -> bool {
    let deadline = tokio::time::Instant::now() + timeout;
    while tokio::time::Instant::now() < deadline {
        let Some(message) =
            kas_server::testing::recv_server_timeout(ws, Duration::from_millis(500)).await
        else {
            break;
        };
        match message {
            ServerMessage::Event { event } if predicate(&event) => return true,
            ServerMessage::Event { .. } | ServerMessage::Response { .. } => {}
            other => panic!("unexpected frame while waiting for event: {other:?}"),
        }
    }
    false
}
