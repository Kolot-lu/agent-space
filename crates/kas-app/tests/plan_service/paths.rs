//! Plan path repos: named prefix, node repo, primary, and a foreign repo.

#[path = "../support/two_repos.rs"]
mod two_repos;

use super::same_missing::other_project;
use super::{fixture, input, upsert};
use kas_app::AppError;
use kas_domain::{PlanNodeKind, PlanPath};
use two_repos::attach_backend_and_frontend;

#[tokio::test]
async fn named_plain_and_foreign_plan_paths() {
    let fx = fixture("plan-paths").await;
    attach_front(&fx).await;
    let product = upsert(&fx, PlanNodeKind::Product, None, "Product").await;
    let loaded = fx.deps.projects.get(fx.project).await.unwrap().unwrap();
    let frontend = loaded.repo_by_name("frontend").expect("frontend").id();
    let backend = loaded.repo_by_name("backend").expect("backend").id();
    let primary = loaded.primary_repo().expect("primary").id();

    let mut named = input(PlanNodeKind::Area, Some(product.id()), "Front");
    named.paths = vec![PlanPath {
        repo: None,
        path: "frontend:src/app.ts".into(),
    }];
    let saved = fx
        .service
        .upsert_node(fx.project, None, named)
        .await
        .expect("named");
    assert_eq!(saved.paths()[0].repo, Some(frontend));
    assert_eq!(saved.paths()[0].path, "src/app.ts");

    let mut with_node = input(PlanNodeKind::Area, Some(product.id()), "NodeRepo");
    with_node.repo = Some(frontend);
    with_node.paths = vec![PlanPath {
        repo: None,
        path: "src/lib.rs".into(),
    }];
    let node_saved = fx
        .service
        .upsert_node(fx.project, None, with_node)
        .await
        .expect("node repo");
    assert_eq!(node_saved.paths()[0].repo, Some(frontend));

    let mut plain = input(PlanNodeKind::Area, Some(product.id()), "Primary");
    plain.paths = vec![PlanPath {
        repo: None,
        path: "src/main.rs".into(),
    }];
    let plain_saved = fx
        .service
        .upsert_node(fx.project, None, plain)
        .await
        .expect("primary");
    assert_eq!(plain_saved.paths()[0].repo, Some(primary));
    assert_eq!(primary, backend);

    let (_git, other) = other_project(&fx.deps, "OtherPaths").await;
    let foreign = other.repos()[0].id();
    let mut bad = input(PlanNodeKind::Area, Some(product.id()), "Foreign");
    bad.paths = vec![PlanPath {
        repo: Some(foreign),
        path: "src/lib.rs".into(),
    }];
    let err = fx
        .service
        .upsert_node(fx.project, None, bad)
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Validation(_)), "{err:?}");
}

async fn attach_front(fx: &super::Fixture) {
    attach_backend_and_frontend(&fx.deps, fx.project, "plan-paths-frontend", "main").await;
}
