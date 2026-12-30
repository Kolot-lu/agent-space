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
    own_pid_100(&fx);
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

#[tokio::test]
async fn capture_preview_screenshot_returns_the_attachment_id() {
    let fx = fixture("kas-mcp-preview-shot").await;
    serve_vite(&fx);
    let args = format!(
        r#"{{"agent":"{}","port":5173,"path":"/docs"}}"#,
        fx.worker_id
    );
    let text = call_coord_tool(&fx, "capture_preview_screenshot", &args).await;
    assert!(text.starts_with("screenshot saved: attachment "), "{text}");
    assert!(text.contains("preview-5173-"), "{text}");
    assert_eq!(
        fx.preview_taker.captures()[0].0,
        "http://127.0.0.1:5173/docs"
    );
    let missing = format!(r#"{{"agent":"{}","port":9999}}"#, fx.worker_id);
    let text = call_coord_tool(&fx, "capture_preview_screenshot", &missing).await;
    assert!(text.contains("not found"), "{text}");
}

fn serve_vite(fx: &crate::common::fixture::Fixture) {
    own_pid_100(fx);
    fx.preview_procs.set(200, 100, None, &["node", "vite"]);
    fx.preview_listening.set(vec![ListeningSocket {
        pid: 200,
        port: 5173,
        bind: BindScope::Loopback,
    }]);
}

fn own_pid_100(fx: &crate::common::fixture::Fixture) {
    fx.preview_roots.set(vec![AgentRoot {
        agent: fx.worker_id,
        pids: vec![100],
        dirs: Vec::new(),
    }]);
}

#[tokio::test]
async fn a_long_server_list_is_capped_and_paths_are_cut() {
    let fx = fixture("kas-mcp-preview-cap").await;
    own_pid_100(&fx);
    let mut sockets = Vec::new();
    for k in 0..25_u32 {
        let pid = 200 + k;
        fx.preview_procs.set(
            pid,
            100,
            None,
            &[
                "/Users/someone/.nvm/bin/node",
                "/Users/someone/app/vite",
                "--port",
            ],
        );
        sockets.push(ListeningSocket {
            pid,
            port: 5000 + u16::try_from(k).expect("k"),
            bind: BindScope::Loopback,
        });
    }
    fx.preview_listening.set(sockets);
    let args = format!(r#"{{"agent":"{}"}}"#, fx.worker_id);
    let text = call_coord_tool(&fx, "list_preview_servers", &args).await;
    assert_eq!(text.lines().count(), 21, "{text}");
    assert_eq!(text.lines().last(), Some("5 more"), "{text}");
    assert!(text.contains("`node vite --port`"), "{text}");
    assert!(!text.contains("/Users"), "{text}");
}
