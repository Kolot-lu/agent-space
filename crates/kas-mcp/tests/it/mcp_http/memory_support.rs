//! Seed helpers for memory MCP tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::super::common::fixture::Fixture;
use super::super::common::http::call_coord_tool;
use kas_domain::{MemoryKind, NewRecord, Sender};

pub(crate) async fn seed_memory(fx: &Fixture) {
    let project = fx.app.projects().get(fx.project_id).await.expect("project");
    let repo = project.primary_repo().expect("repo").id();
    fx.memory_fakes
        .index_rust_fn(fx.project_id, repo, "src/lib.rs", "fn alpha()")
        .await
        .unwrap();
    fx.memory_fakes
        .cache_summary(fx.project_id, repo, "", "crate overview", "tree-root")
        .await
        .unwrap();
    fx.memory_fakes
        .cache_summary(fx.project_id, repo, "src", "src module", "tree-src")
        .await
        .unwrap();
    fx.app
        .memory()
        .remember(
            fx.project_id,
            Sender::User,
            NewRecord {
                kind: MemoryKind::Fact,
                title: "Index lock".into(),
                body: "the indexer holds a write lock".into(),
                tags: Vec::new(),
                links: Vec::new(),
            },
        )
        .await
        .unwrap();
}

pub(crate) async fn create_and_assign(fx: &Fixture, title: &str, agent: &str) -> String {
    let created = call_coord_tool(
        fx,
        "create_task",
        &format!(r#"{{"title":"{title}","role":"core"}}"#),
    )
    .await;
    let id = task_id_from(&created);
    let assigned = call_coord_tool(
        fx,
        "assign_task",
        &format!(r#"{{"task":"{id}","agent":"{agent}"}}"#),
    )
    .await;
    assert!(assigned.contains("assigned"), "{assigned}");
    id
}

pub(crate) fn task_id_from(created: &str) -> String {
    created
        .split("id=")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .expect("task id")
        .to_owned()
}
