//! MCP coordinator `list_preview_servers` text.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::fixture::fixture;
use crate::common::http::call_coord_tool;
use kas_app::{AgentRoot, ListeningSocket};
use kas_domain::BindScope;

#[tokio::test]
async fn list_preview_servers_names_the_servers_of_an_agent() {
    let fx = fixture("kas-mcp-preview").await;
    let args = format!(r#"{{"agent":"{}"}}"#, fx.worker_id);
    let call = || call_coord_tool(&fx, "list_preview_servers", &args);
    assert_eq!(call().await, "no servers detected");
    fx.preview_roots.set(vec![AgentRoot {
        agent: fx.worker_id,
        pids: vec![100],
        dirs: Vec::new(),
    }]);
    fx.preview_procs.set(200, 100, None, &["node", "vite"]);
    fx.preview_procs
        .set(201, 100, None, &["postgres", "-D", "d"]);
    fx.preview_listening.set(vec![
        ListeningSocket {
            pid: 200,
            port: 5173,
            bind: BindScope::Any,
        },
        ListeningSocket {
            pid: 201,
            port: 5432,
            bind: BindScope::Loopback,
        },
    ]);
    let text = call().await;
    assert!(
        text.contains(":5173 frontend dev server [up, exposed to the network]"),
        "{text}"
    );
    assert!(text.contains("http://localhost:5173"), "{text}");
    assert!(text.contains(":5432 database [up]"), "{text}");
    assert!(
        !text.contains("localhost:5432"),
        "no link for a database: {text}"
    );
}
