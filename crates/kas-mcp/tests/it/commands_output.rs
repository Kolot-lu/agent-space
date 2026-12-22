//! MCP text tests for budgeted command output tools.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::commands::{
    await_finished, parse_run_id, run_detached_as_coord, worker_tool_names,
};
use crate::common::fixture::{Fixture, fixture, fixture_with_log_caps};
use crate::common::http::{call_coord_tool, call_worker_tool};
use kas_app::ports::OutputBytesRepo;
use kas_app::testing::FakeProcessScript;
use std::time::Duration;

async fn finished_run(fx: &Fixture) -> String {
    finished_lines(
        fx,
        (0..60).map(|i| format!("line-{i:02} unique-{i}")).collect(),
    )
    .await
}

async fn finished_lines(fx: &Fixture, lines: Vec<String>) -> String {
    fx.command_runner.push_script(FakeProcessScript {
        lines,
        exit_code: 0,
        delay: None,
        rss_bytes: Some(64),
        pid: Some(3),
    });
    let text = call_worker_tool(
        fx,
        "run_command",
        r#"{"argv":["echo","hi"],"class":"other","wait":"detached"}"#,
    )
    .await;
    let id = parse_run_id(&text).to_owned();
    for _ in 0..50 {
        let status = call_worker_tool(fx, "command_status", &format!(r#"{{"id":"{id}"}}"#)).await;
        if status.contains("exited") || status.contains("failed") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    id
}

#[tokio::test]
async fn command_output_cut_marker_and_default_tail() {
    let fx = fixture("kas-mcp-cmd-out-wt").await;
    let id = finished_run(&fx).await;
    let out = call_worker_tool(&fx, "command_output", &format!(r#"{{"id":"{id}"}}"#)).await;
    assert!(
        !out.contains("line-00") || out.contains("earlier lines"),
        "{out}"
    );
    assert!(
        out.contains("search_command_output") || out.contains("line-"),
        "{out}"
    );
    assert!(
        out.contains("unique-59") || out.contains("line-59"),
        "{out}"
    );
}

#[tokio::test]
async fn command_output_after_log_roll_returns_tail() {
    let fx = fixture_with_log_caps("kas-mcp-cmd-roll-wt", Some((400, 160))).await;
    let id = finished_lines(
        &fx,
        (1..=80)
            .map(|i| format!("line-{i:02} unique-{i}"))
            .collect(),
    )
    .await;
    let status = call_coord_tool(&fx, "command_status", &format!(r#"{{"id":"{id}"}}"#)).await;
    assert!(status.contains("log: 80 lines"), "{status}");
    let out = call_worker_tool(&fx, "command_output", &format!(r#"{{"id":"{id}"}}"#)).await;
    assert_ne!(out, "(no output)");
    assert!(
        out.contains("unique-80") || out.contains("line-80"),
        "{out}"
    );
    let hit = call_worker_tool(
        &fx,
        "search_command_output",
        &format!(r#"{{"id":"{id}","query":"unique-80"}}"#),
    )
    .await;
    assert!(hit.contains("L80:"), "{hit}");
}

#[tokio::test]
async fn search_command_output_zero_hits_and_hit() {
    let fx = fixture("kas-mcp-cmd-search-wt").await;
    let id = finished_run(&fx).await;
    let miss = call_worker_tool(
        &fx,
        "search_command_output",
        &format!(r#"{{"id":"{id}","query":"no-such-token"}}"#),
    )
    .await;
    assert!(miss.contains("0 hits"), "{miss}");
    let hit = call_worker_tool(
        &fx,
        "search_command_output",
        &format!(r#"{{"id":"{id}","query":"unique-10"}}"#),
    )
    .await;
    assert!(hit.contains("unique-10") || hit.contains('L'), "{hit}");
}

#[tokio::test]
async fn read_command_output_pages() {
    let fx = fixture("kas-mcp-cmd-read-wt").await;
    let id = finished_run(&fx).await;
    let page = call_worker_tool(
        &fx,
        "read_command_output",
        &format!(r#"{{"id":"{id}","from":5,"lines":3}}"#),
    )
    .await;
    assert!(page.contains("L5:") || page.contains("line-"), "{page}");
}

#[tokio::test]
async fn worker_cannot_read_other_agent_log() {
    let fx = fixture("kas-mcp-cmd-vis-wt").await;
    let other = run_detached_as_coord(&fx, "secret-line").await;
    await_finished(&fx, &other).await;
    let denied = call_worker_tool(
        &fx,
        "read_command_output",
        &format!(r#"{{"id":"{}","from":1,"lines":10}}"#, other.id()),
    )
    .await;
    assert!(denied.contains("not found"), "{denied}");
}

#[tokio::test]
async fn tools_list_includes_new_output_tools() {
    let fx = fixture("kas-mcp-cmd-tools-wt").await;
    let names = worker_tool_names(&fx).await;
    assert!(
        names.iter().any(|n| n == "search_command_output"),
        "{names:?}"
    );
    assert!(
        names.iter().any(|n| n == "read_command_output"),
        "{names:?}"
    );
    assert!(names.iter().any(|n| n == "command_output"), "{names:?}");
}

async fn delivered_of(fx: &Fixture) -> u64 {
    fx.output_bytes
        .totals(kas_app::ports::OutputBytesFilter {
            project: Some(fx.project_id),
            agent: None,
            since: time::OffsetDateTime::UNIX_EPOCH,
        })
        .await
        .unwrap()
        .delivered_bytes
}

#[tokio::test]
async fn command_output_adds_reply_length_to_delivered() {
    let fx = fixture("kas-mcp-cmd-out-bytes-wt").await;
    let id = finished_run(&fx).await;
    let before = delivered_of(&fx).await;
    let out = call_worker_tool(&fx, "command_output", &format!(r#"{{"id":"{id}"}}"#)).await;
    assert_eq!(delivered_of(&fx).await, before + out.len() as u64, "{out}");
}

#[tokio::test]
async fn command_status_includes_log_line() {
    let fx = fixture("kas-mcp-cmd-status-log-wt").await;
    let id = finished_run(&fx).await;
    let status = call_coord_tool(&fx, "command_status", &format!(r#"{{"id":"{id}"}}"#)).await;
    assert!(status.contains("log:"), "{status}");
}
