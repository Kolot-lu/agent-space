//! Repo filters on memory MCP tools.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::memory_support::seed_memory;
use crate::common::fixture::fixture;
use crate::common::http::call_coord_tool;
use kas_app::ports::SearchIndex;
use kas_domain::{Chunk, ChunkSource, SearchKind};

#[tokio::test]
async fn search_and_code_map_filter_by_repo_and_prefix_paths() {
    let fx = fixture("kas-mcp-memory-wt").await;
    seed_memory(&fx).await;
    let frontend = add_frontend(&fx).await;
    fx.memory_fakes
        .index_rust_fn(fx.project_id, frontend, "src/lib.rs", "fn beta()")
        .await
        .unwrap();
    let blob = "ab".repeat(20);
    let primary = fx
        .app
        .projects()
        .get(fx.project_id)
        .await
        .expect("project")
        .primary_repo()
        .expect("repo")
        .id();
    fx.memory_fakes
        .search
        .upsert_chunks(
            fx.project_id,
            &[
                symbol_chunk(primary, &blob, "alpha", "fn alpha()"),
                symbol_chunk(frontend, &blob, "beta", "fn beta()"),
            ],
        )
        .await
        .unwrap();

    let prefixed = call_coord_tool(&fx, "get_code_map", "{}").await;
    assert!(
        prefixed.contains("frontend:src/lib.rs:1 function fn beta()"),
        "{prefixed}"
    );

    let filtered = call_coord_tool(&fx, "get_code_map", r#"{"repo":"frontend"}"#).await;
    assert!(filtered.contains("fn beta()"), "{filtered}");
    assert!(!filtered.contains("fn alpha()"), "{filtered}");

    let named = call_coord_tool(&fx, "get_code_map", r#"{"path":"frontend:src"}"#).await;
    assert!(named.contains("frontend:src/lib.rs"), "{named}");
    assert!(!named.contains("fn alpha()"), "{named}");

    let search = call_coord_tool(
        &fx,
        "search_memory",
        r#"{"query":"beta","kinds":["symbol"],"repo":"frontend"}"#,
    )
    .await;
    assert!(search.contains("fn beta()"), "{search}");
    assert!(!search.contains("fn alpha()"), "{search}");

    let unknown = call_coord_tool(&fx, "get_code_map", r#"{"repo":"missing"}"#).await;
    assert!(unknown.contains("unknown repo"), "{unknown}");
}

fn symbol_chunk(repo: kas_domain::RepoId, blob: &str, qualified: &str, text: &str) -> Chunk {
    Chunk {
        key: format!("sym:{repo}:{blob}:{qualified}"),
        kind: SearchKind::Symbol,
        source: ChunkSource::Symbol {
            path: "src/lib.rs".into(),
            qualified: qualified.into(),
        },
        path: Some("src/lib.rs".into()),
        repo: Some(repo),
        title: qualified.into(),
        text: text.into(),
    }
}

async fn add_frontend(fx: &crate::common::fixture::Fixture) -> kas_domain::RepoId {
    let frontend_id = "00000000-0000-0000-0000-000000000042".parse().expect("id");
    let root = fx.project_root.join("frontend-repo");
    std::fs::create_dir_all(&root).expect("dir");
    kas_app::testing::write_bare_git_dir(&root, "main");
    let mut stored = fx.app.projects().get(fx.project_id).await.expect("project");
    let frontend = kas_domain::Repo::new(
        frontend_id,
        stored.id(),
        kas_domain::RepoName::new("frontend").expect("name"),
        root,
        "main".into(),
        None,
        Vec::new(),
    )
    .expect("repo");
    let mut listed = stored.repos().to_vec();
    listed.push(frontend);
    stored.set_repos(listed).expect("repos");
    fx.app.deps().projects.save(&stored).await.expect("save");
    frontend_id
}
