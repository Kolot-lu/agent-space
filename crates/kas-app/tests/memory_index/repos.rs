//! Same relative path in two repositories does not collide.

use super::support::{blob, chunk_keys, fixture, seed_file, symbol_key};
use kas_app::ports::{CodeMapRepo, SearchIndex, SummaryRepo};
use kas_domain::test_support::abs_path;
use kas_domain::{Chunk, ChunkSource, MemoryQuery, Repo, RepoId, RepoName, SearchKind};
use uuid::Uuid;

#[tokio::test]
async fn same_path_in_two_repos_is_indexed_with_distinct_keys() {
    let fx = fixture().await;
    let frontend = attach_frontend(&fx).await;
    let hash = blob(1);
    seed_file(&fx, "src/lib.rs", &hash, "alpha", "alphatoken");
    fx.fakes
        .files
        .set_tracked(vec![("src/lib.rs".into(), hash.clone())]);

    let report = fx.service.refresh_index(fx.project).await.expect("refresh");
    assert_eq!(report.files_indexed, 2);

    let files = fx.fakes.code_map.files(fx.project).await.expect("files");
    assert_eq!(files.len(), 2);
    assert!(files.iter().all(|file| file.path == "src/lib.rs"));
    assert!(files.iter().any(|file| file.repo == Some(fx.repo)));
    assert!(files.iter().any(|file| file.repo == Some(frontend)));

    let symbols = fx
        .fakes
        .code_map
        .symbols(fx.project, None, Some("src/lib.rs"), 10)
        .await
        .expect("symbols");
    assert_eq!(symbols.len(), 2);
    assert!(symbols.iter().all(|symbol| symbol.qualified == "alpha"));
    assert!(symbols.iter().any(|symbol| symbol.repo == Some(fx.repo)));
    assert!(symbols.iter().any(|symbol| symbol.repo == Some(frontend)));

    let only = fx
        .fakes
        .code_map
        .symbols(fx.project, Some(frontend), Some("src/lib.rs"), 10)
        .await
        .expect("filtered");
    assert_eq!(only.len(), 1);
    assert_eq!(only[0].repo, Some(frontend));

    let primary_key = symbol_key(fx.repo, "src/lib.rs", "alpha");
    let frontend_key = symbol_key(frontend, "src/lib.rs", "alpha");
    assert_ne!(primary_key, frontend_key);
    assert_eq!(
        chunk_keys(&fx, &[primary_key.clone(), frontend_key.clone()]).await,
        vec![primary_key, frontend_key]
    );

    let mut query = MemoryQuery::new("alphatoken");
    query.kinds = vec![SearchKind::Symbol];
    query.repo = Some(frontend);
    let hits = fx.service.search(fx.project, query).await.expect("search");
    assert_eq!(hits.hits.len(), 1);
    assert_eq!(hits.hits[0].repo, Some(frontend));
}

#[tokio::test]
async fn summaries_exist_for_both_repos() {
    let fx = fixture().await;
    let frontend = attach_frontend(&fx).await;
    seed_file(&fx, "src/lib.rs", &blob(1), "alpha", "alphatoken");
    fx.fakes
        .files
        .set_tracked(vec![("src/lib.rs".into(), blob(1))]);
    fx.service.refresh_index(fx.project).await.expect("index");
    fx.fakes.files.set_tree_hash("src", "hs");
    fx.service
        .refresh_summary(fx.project, "src")
        .await
        .expect("summaries");

    let primary = fx
        .fakes
        .summaries
        .get(fx.project, fx.repo, "src")
        .await
        .expect("primary")
        .expect("saved");
    let other = fx
        .fakes
        .summaries
        .get(fx.project, frontend, "src")
        .await
        .expect("frontend")
        .expect("saved");
    assert_eq!(primary.repo, fx.repo);
    assert_eq!(other.repo, frontend);
    let calls = fx.fakes.summarizer.calls();
    assert!(
        calls
            .iter()
            .any(|call| call.repo == fx.repo && call.path == "src")
    );
    assert!(
        calls
            .iter()
            .any(|call| call.repo == frontend && call.path == "src")
    );
}

#[tokio::test]
async fn first_refresh_rewrites_legacy_symbol_keys() {
    let fx = fixture().await;
    let hash = blob(1);
    seed_file(&fx, "src/lib.rs", &hash, "alpha", "alphatoken");
    fx.fakes
        .files
        .set_tracked(vec![("src/lib.rs".into(), hash.clone())]);
    fx.service.refresh_index(fx.project).await.expect("first");

    let current = symbol_key(fx.repo, "src/lib.rs", "alpha");
    let legacy = format!("sym:{}:alpha", hash.as_str());
    fx.fakes
        .search
        .remove_chunks(fx.project, std::slice::from_ref(&current))
        .await
        .expect("drop current");
    fx.fakes
        .search
        .upsert_chunks(
            fx.project,
            &[Chunk {
                key: legacy.clone(),
                kind: SearchKind::Symbol,
                source: ChunkSource::Symbol {
                    path: "src/lib.rs".into(),
                    qualified: "alpha".into(),
                },
                path: Some("src/lib.rs".into()),
                repo: None,
                title: "alpha".into(),
                text: "fn alpha()".into(),
            }],
        )
        .await
        .expect("legacy chunk");

    let report = fx.service.refresh_index(fx.project).await.expect("rewrite");
    assert_eq!(report.files_indexed, 0);
    assert_eq!(report.files_unchanged, 1);
    assert_eq!(
        chunk_keys(&fx, std::slice::from_ref(&current)).await,
        vec![current]
    );
    assert_eq!(chunk_keys(&fx, &[legacy]).await, Vec::<String>::new());
}

async fn attach_frontend(fx: &super::support::Fixture) -> RepoId {
    let frontend_id = RepoId::from_uuid(Uuid::from_u128(0x42));
    let mut stored = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("get")
        .expect("saved");
    stored
        .set_repos({
            let mut listed = stored.repos().to_vec();
            listed.push(
                Repo::new(
                    frontend_id,
                    stored.id(),
                    RepoName::new("frontend").expect("name"),
                    abs_path("memory-index-frontend"),
                    "main".into(),
                    None,
                    Vec::new(),
                )
                .expect("repo"),
            );
            listed
        })
        .expect("repos");
    fx.deps.projects.save(&stored).await.expect("save");
    frontend_id
}
