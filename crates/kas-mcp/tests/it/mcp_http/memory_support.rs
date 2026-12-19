//! Seed helpers for memory MCP tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::super::common::fixture::Fixture;
use super::super::common::http::call_coord_tool;
use kas_app::ports::{CodeMapRepo, SummaryRepo};
use kas_domain::{
    BlobHash, FileIndex, Language, MemoryKind, ModuleSummary, NewRecord, RepoId, Sender, Symbol,
    SymbolKind,
};
use std::str::FromStr;
use time::OffsetDateTime;

pub(crate) async fn seed_memory(fx: &Fixture) {
    let repo = RepoId::from_str("00000000-0000-0000-0000-000000000007").unwrap();
    fx.memory_fakes
        .code_map
        .save_file(
            fx.project_id,
            repo,
            &FileIndex {
                path: "src/lib.rs".into(),
                blob: BlobHash::new("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap(),
                language: Language::Rust,
                symbols: vec![Symbol {
                    name: "alpha".into(),
                    qualified: "alpha".into(),
                    kind: SymbolKind::Function,
                    path: "src/lib.rs".into(),
                    line_start: 1,
                    line_end: 2,
                    signature: "fn alpha()".into(),
                    doc: None,
                    body: String::new(),
                    rank: 1.0,
                }],
                references: Vec::new(),
            },
        )
        .await
        .unwrap();
    save_summary(fx, "", "crate overview", "tree-root").await;
    save_summary(fx, "src", "src module", "tree-src").await;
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

async fn save_summary(fx: &Fixture, path: &str, text: &str, hash: &str) {
    fx.memory_fakes
        .summaries
        .save(&ModuleSummary {
            project: fx.project_id,
            path: path.into(),
            text: text.into(),
            source_hash: hash.into(),
            generated_at: OffsetDateTime::UNIX_EPOCH,
        })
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
