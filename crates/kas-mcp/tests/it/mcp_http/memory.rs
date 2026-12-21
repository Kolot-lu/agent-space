//! MCP memory tools on seeded fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::memory_support::{create_and_assign, seed_memory, task_id_from};
use crate::common::fixture::{create_other_project, fixture};
use crate::common::http::{call_coord_tool, call_worker_tool, post_ok, router_for, tool_names};
use crate::common::{INIT_BODY, LIST_BODY};
use kas_app::ports::{EmbedderStatus, SearchIndex};
use kas_domain::{
    Chunk, ChunkSource, MemoryKind, NewRecord, PlanNodeId, PlanRef, SearchKind, Sender,
};
use kas_mcp::ToolsetKind;
use std::str::FromStr;

#[tokio::test]
async fn memory_tools_are_listed_and_worker_omits_supersede() {
    let fx = fixture("kas-mcp-memory-wt").await;
    let coord = router_for(&fx, ToolsetKind::Coordinator);
    let _ = post_ok(coord.clone(), "tok-coord", INIT_BODY).await;
    let coord_names = tool_names(&post_ok(coord, "tok-coord", LIST_BODY).await);
    for name in [
        "get_project_overview",
        "get_code_map",
        "get_module_summary",
        "search_memory",
        "get_memory_record",
        "get_task_context",
        "remember",
        "supersede",
        "retire_memory",
    ] {
        assert!(
            coord_names.iter().any(|listed| listed == name),
            "missing {name} in {coord_names:?}"
        );
    }
    let worker = router_for(&fx, ToolsetKind::Worker);
    let worker_names = tool_names(&post_ok(worker, "tok-worker", LIST_BODY).await);
    assert!(
        !worker_names.iter().any(|listed| listed == "supersede"),
        "{worker_names:?}"
    );
    assert!(
        !worker_names.iter().any(|listed| listed == "retire_memory"),
        "{worker_names:?}"
    );
    assert!(worker_names.iter().any(|listed| listed == "remember"));
}

#[tokio::test]
async fn memory_read_tools_return_seeded_data() {
    let fx = fixture("kas-mcp-memory-wt").await;
    seed_memory(&fx).await;
    let overview = call_coord_tool(&fx, "get_project_overview", "{}").await;
    assert!(overview.contains("project Demo"), "{overview}");
    assert!(overview.contains("crate overview"), "{overview}");
    assert!(
        overview.contains("src/lib.rs:1 function fn alpha()"),
        "{overview}"
    );
    let map = call_coord_tool(&fx, "get_code_map", "{}").await;
    assert!(map.contains("src/lib.rs:1 function fn alpha()"), "{map}");
    let summary = call_coord_tool(&fx, "get_module_summary", r#"{"path":"src"}"#).await;
    assert!(summary.contains("src module"), "{summary}");
    let missing = call_coord_tool(&fx, "get_module_summary", r#"{"path":"missing"}"#).await;
    assert_eq!(
        missing,
        "summary of missing is being written; ask again in a minute"
    );
    let search = call_coord_tool(&fx, "search_memory", r#"{"query":"write lock"}"#).await;
    assert!(search.contains("[fact] Index lock"), "{search}");
    assert!(
        search.contains("mode: keyword-only (semantic search is off or not ready)")
            || search.contains("mode: hybrid"),
        "{search}"
    );
    let id = call_coord_tool(
        &fx,
        "remember",
        r#"{"kind":"fact","title":"Kept","body":"remember returns an id"}"#,
    )
    .await;
    let record = call_coord_tool(&fx, "get_memory_record", &format!(r#"{{"id":"{id}"}}"#)).await;
    assert!(record.contains("kind=fact"), "{record}");
    assert!(record.contains("title=Kept"), "{record}");
    assert!(record.contains("body=remember returns an id"), "{record}");
}

#[tokio::test]
async fn missing_summary_is_queued_and_reported_as_being_written() {
    let fx = fixture("kas-mcp-memory-wt").await;
    let missing = call_coord_tool(&fx, "get_module_summary", r#"{"path":"missing"}"#).await;
    assert_eq!(
        missing,
        "summary of missing is being written; ask again in a minute"
    );
    let pending = fx.app.memory().pending_summaries();
    assert!(
        pending.iter().any(|(_, path)| path == "missing"),
        "{pending:?}"
    );
}

#[tokio::test]
async fn stale_summary_keeps_the_stale_note_and_is_queued() {
    let fx = fixture("kas-mcp-memory-wt").await;
    seed_memory(&fx).await;
    let summary = call_coord_tool(&fx, "get_module_summary", r#"{"path":"src"}"#).await;
    assert!(summary.contains("src module"), "{summary}");
    assert!(summary.contains("(stale)"), "{summary}");
    let pending = fx.app.memory().pending_summaries();
    assert!(pending.iter().any(|(_, path)| path == "src"), "{pending:?}");
}

#[tokio::test]
async fn missing_overview_is_queued_and_reported_as_being_written() {
    let fx = fixture("kas-mcp-memory-wt").await;
    let overview = call_coord_tool(&fx, "get_project_overview", "{}").await;
    assert!(
        overview.contains("summary of project overview is being written; ask again in a minute"),
        "{overview}"
    );
    let pending = fx.app.memory().pending_summaries();
    assert!(
        pending.iter().any(|(_, path)| path.is_empty()),
        "{pending:?}"
    );
}

#[tokio::test]
async fn search_memory_reports_keyword_only_when_embedder_disabled() {
    let fx = fixture("kas-mcp-memory-wt").await;
    fx.memory_fakes
        .embedder
        .set_status(EmbedderStatus::Disabled);
    let _ = call_coord_tool(
        &fx,
        "remember",
        r#"{"kind":"fact","title":"Offline","body":"keyword still finds this"}"#,
    )
    .await;
    let search = call_coord_tool(&fx, "search_memory", r#"{"query":"keyword"}"#).await;
    assert!(
        search.contains("mode: keyword-only (semantic search is off or not ready)"),
        "{search}"
    );
    let unknown = call_coord_tool(
        &fx,
        "search_memory",
        r#"{"query":"keyword","kinds":["nope"]}"#,
    )
    .await;
    assert!(unknown.contains("unknown search kind"), "{unknown}");
}

#[tokio::test]
async fn search_memory_kinds_plan_returns_a_plan_hit_line() {
    let fx = fixture("kas-mcp-memory-wt").await;
    let node = PlanNodeId::from_str("1a2b3c4d-0000-0000-0000-000000000001").expect("node");
    fx.memory_fakes
        .search
        .upsert_chunks(
            fx.project_id,
            &[Chunk {
                key: "plan:node:login@0123456789abcdef".into(),
                kind: SearchKind::Plan,
                source: ChunkSource::Plan(PlanRef::Node(node)),
                path: None,
                repo: None,
                title: "Login form".into(),
                text: "Login form collect credentials".into(),
            }],
        )
        .await
        .expect("plan chunk");
    let search = call_coord_tool(
        &fx,
        "search_memory",
        r#"{"query":"Login form","kinds":["plan"]}"#,
    )
    .await;
    assert!(search.contains("[plan] Login form"), "{search}");
    assert!(search.contains("plan node 1a2b3c4d"), "{search}");
}

#[tokio::test]
async fn remember_refuses_rule_and_hides_foreign_records() {
    let fx = fixture("kas-mcp-memory-wt").await;
    let refused = call_coord_tool(
        &fx,
        "remember",
        r#"{"kind":"rule","title":"No","body":"rules go through propose_rule"}"#,
    )
    .await;
    assert!(refused.contains("use propose_rule for rules"), "{refused}");
    let (other_git, other) = create_other_project(&fx).await;
    let foreign = fx
        .app
        .memory()
        .remember(
            other.id(),
            Sender::User,
            NewRecord {
                kind: MemoryKind::Fact,
                title: "Foreign".into(),
                body: "other project".into(),
                tags: Vec::new(),
                links: Vec::new(),
            },
        )
        .await
        .unwrap();
    let _keep = other_git;
    let text = call_coord_tool(
        &fx,
        "get_memory_record",
        &format!(r#"{{"id":"{}"}}"#, foreign.id()),
    )
    .await;
    assert!(text.contains("not found"), "{text}");
}

#[tokio::test]
async fn worker_reads_only_own_task_context() {
    let fx = fixture("kas-mcp-memory-wt").await;
    let mine = create_and_assign(&fx, "Mine", &fx.worker_id.to_string()).await;
    let other = call_coord_tool(&fx, "create_task", r#"{"title":"Other","role":"core"}"#).await;
    let other_id = task_id_from(&other);
    let own = call_worker_tool(&fx, "get_task_context", "{}").await;
    assert!(own.contains("## Task"), "{own}");
    assert!(own.contains("Mine"), "{own}");
    let blocked = call_worker_tool(
        &fx,
        "get_task_context",
        &format!(r#"{{"task_id":"{other_id}"}}"#),
    )
    .await;
    assert!(blocked.contains("not found"), "{blocked}");
    let coord = call_coord_tool(
        &fx,
        "get_task_context",
        &format!(r#"{{"task_id":"{mine}"}}"#),
    )
    .await;
    assert!(coord.contains("Mine"), "{coord}");
}

#[tokio::test]
async fn complete_task_saves_learnings_and_assign_delivers_context() {
    let fx = fixture("kas-mcp-memory-wt").await;
    let _ = create_and_assign(&fx, "Ship it", &fx.worker_id.to_string()).await;
    let inbox = call_worker_tool(&fx, "read_inbox", r#"{"unread_only":false}"#).await;
    assert!(inbox.contains("Task context for Ship it"), "{inbox}");
    let done = call_worker_tool(
        &fx,
        "complete_task",
        r#"{"summary":"done","learnings":["first lesson","second lesson"]}"#,
    )
    .await;
    assert!(done.contains("completed"), "{done}");
    let first = call_coord_tool(
        &fx,
        "search_memory",
        r#"{"query":"first lesson","kinds":["learning"]}"#,
    )
    .await;
    let second = call_coord_tool(
        &fx,
        "search_memory",
        r#"{"query":"second lesson","kinds":["learning"]}"#,
    )
    .await;
    assert!(first.contains("[learning]"), "{first}");
    assert!(second.contains("[learning]"), "{second}");
}
