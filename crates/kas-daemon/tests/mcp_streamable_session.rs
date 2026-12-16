//! Regression: composed `/mcp` must issue `Mcp-Session-Id` (Claude Code requires it).

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use axum::http::StatusCode;
use kas_domain::{AgentId, ProjectId};
use kas_mcp::{McpCaller, ToolsetKind};
use std::str::FromStr;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

#[tokio::test]
async fn initialize_issues_session_id_and_tools_list_needs_it() {
    let data = tempfile::tempdir().expect("data dir");
    let script = data.path().join("script.json");
    std::fs::write(&script, r#"{"session_id":"fake","turns":[]}"#).expect("script");

    let relay = common::start_relay_server(data.path().to_path_buf(), "ui-token", script).await;
    let token = "session-bearer-token";
    relay
        .mcp_tokens
        .insert(
            token,
            McpCaller {
                agent_id: AgentId::from_str("00000000-0000-0000-0000-000000000001").unwrap(),
                project_id: ProjectId::from_str("00000000-0000-0000-0000-000000000002").unwrap(),
                toolset: ToolsetKind::Coordinator,
            },
        )
        .unwrap();

    let (status, session, init_body) =
        common::initialize_session(relay.mcp_router.clone(), token).await;
    assert_eq!(status, StatusCode::OK, "initialize: {init_body}");
    let session = session.expect("initialize must return Mcp-Session-Id for Claude Code");
    assert!(
        !session.is_empty(),
        "Mcp-Session-Id must be non-empty: {init_body}"
    );

    let (listed_status, listed) =
        common::list_tools(relay.mcp_router.clone(), token, Some(&session)).await;
    assert_eq!(
        listed_status,
        StatusCode::OK,
        "tools/list with session: {listed}"
    );
    let tools = listed
        .pointer("/result/tools")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    assert!(
        tools
            .iter()
            .any(|tool| tool.get("name").and_then(|n| n.as_str()) == Some("whoami")),
        "expected whoami in tools/list: {listed}"
    );

    let (no_session_status, no_session_body) =
        common::list_tools(relay.mcp_router.clone(), token, None).await;
    let body_text = no_session_body.to_string();
    assert!(
        no_session_status == StatusCode::BAD_REQUEST
            || body_text.to_ascii_lowercase().contains("session"),
        "tools/list without Mcp-Session-Id must fail; status={no_session_status} body={no_session_body}"
    );

    // Real TCP path (Host includes port) still returns the session header.
    let raw = timeout(Duration::from_secs(20), raw_initialize(relay.addr, token))
        .await
        .expect("raw initialize timed out")
        .expect("raw initialize");
    assert!(
        raw.to_ascii_lowercase().contains("mcp-session-id:"),
        "TCP initialize must include Mcp-Session-Id:\n{raw}"
    );
}

async fn raw_initialize(addr: std::net::SocketAddr, token: &str) -> std::io::Result<String> {
    let mut stream = TcpStream::connect(addr).await?;
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test-client","version":"1.0"}}}"#;
    let request = format!(
        "POST /mcp HTTP/1.1\r\n\
         Host: {addr}\r\n\
         Content-Type: application/json\r\n\
         Accept: application/json, text/event-stream\r\n\
         Authorization: Bearer {token}\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\
         \r\n\
         {body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).await?;
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}
