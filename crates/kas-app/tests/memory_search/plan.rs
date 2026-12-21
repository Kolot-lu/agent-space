//! Plan nodes, phases and tasks indexed into memory search.

use super::support::{fixture, save_project};
use kas_app::ports::{PlanRepo, SearchIndex};
use kas_app::testing::{FakePlanRepo, save_plan_node, save_plan_phase, save_plan_task};
use kas_domain::{MemoryQuery, NodeInput, PlanNode, PlanNodeKind, ProjectId, SearchKind};
use std::sync::Arc;
use time::OffsetDateTime;

struct PlanFx {
    inner: super::support::Fixture,
    plans: Arc<FakePlanRepo>,
}

async fn plan_fx() -> PlanFx {
    let mut inner = fixture().await;
    let plans = Arc::new(FakePlanRepo::new());
    inner.service = kas_app::services::MemoryService::new(inner.deps.clone(), inner.fakes.deps())
        .with_plans(Arc::clone(&plans) as Arc<dyn PlanRepo>);
    PlanFx { inner, plans }
}

async fn save_node(fx: &PlanFx, project: ProjectId, title: &str, description: &str) -> PlanNode {
    save_plan_node(
        fx.inner.deps.ids.as_ref(),
        fx.plans.as_ref(),
        project,
        title,
        description,
    )
    .await
    .expect("node")
}

#[tokio::test]
async fn node_phase_and_task_become_plan_chunks() {
    let fx = plan_fx().await;
    let node = save_node(&fx, fx.inner.project, "Login form", "collect credentials").await;
    save_plan_phase(
        fx.inner.deps.ids.as_ref(),
        fx.plans.as_ref(),
        fx.inner.project,
        "Auth",
        "users can sign in",
    )
    .await
    .expect("phase");
    save_plan_task(
        fx.inner.deps.ids.as_ref(),
        fx.inner.deps.tasks.as_ref(),
        fx.inner.project,
        "Wire login",
        "use the session cookie",
    )
    .await
    .expect("task");
    let written = fx
        .inner
        .service
        .index_plan(fx.inner.project)
        .await
        .expect("index");
    assert_eq!(written, 3);
    let keys = fx
        .inner
        .fakes
        .search
        .chunk_keys(fx.inner.project, "plan:")
        .await
        .expect("keys");
    assert_eq!(keys.len(), 3);
    let results = fx
        .inner
        .service
        .search(
            fx.inner.project,
            MemoryQuery {
                text: "Login form".into(),
                kinds: vec![SearchKind::Plan],
                path: None,
                repo: None,
                limit: 10,
            },
        )
        .await
        .expect("search");
    assert!(
        results.hits.iter().any(|hit| hit.title == node.title()),
        "{:?}",
        results.hits
    );
}

#[tokio::test]
async fn editing_a_node_title_replaces_its_key() {
    let fx = plan_fx().await;
    let mut node = save_node(&fx, fx.inner.project, "Old title", "same body").await;
    fx.inner
        .service
        .index_plan(fx.inner.project)
        .await
        .expect("index");
    let before = fx
        .inner
        .fakes
        .search
        .chunk_keys(fx.inner.project, "plan:node:")
        .await
        .expect("keys");
    node.update(
        NodeInput {
            parent: None,
            kind: PlanNodeKind::Product,
            title: "New title".into(),
            description: "same body".into(),
            stack: Vec::new(),
            paths: Vec::new(),
            decisions: Vec::new(),
            repo: None,
            order: None,
        },
        0,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("update");
    fx.plans.save_node(&node).await.expect("save");
    let written = fx
        .inner
        .service
        .index_plan(fx.inner.project)
        .await
        .expect("reindex");
    assert_eq!(written, 1);
    let after = fx
        .inner
        .fakes
        .search
        .chunk_keys(fx.inner.project, "plan:node:")
        .await
        .expect("keys");
    assert_eq!(after.len(), 1);
    assert_ne!(before, after);
}

#[tokio::test]
async fn unchanged_second_run_writes_zero() {
    let fx = plan_fx().await;
    save_node(&fx, fx.inner.project, "Stable node", "unchanged").await;
    fx.inner
        .service
        .index_plan(fx.inner.project)
        .await
        .expect("index");
    let again = fx
        .inner
        .service
        .index_plan(fx.inner.project)
        .await
        .expect("again");
    assert_eq!(again, 0);
}

#[tokio::test]
async fn deleting_a_node_removes_its_chunk() {
    let fx = plan_fx().await;
    let node = save_node(&fx, fx.inner.project, "Gone node", "delete me").await;
    fx.inner
        .service
        .index_plan(fx.inner.project)
        .await
        .expect("index");
    fx.plans
        .delete_nodes(fx.inner.project, &[node.id()])
        .await
        .expect("delete");
    fx.inner
        .service
        .index_plan(fx.inner.project)
        .await
        .expect("reindex");
    let keys = fx
        .inner
        .fakes
        .search
        .chunk_keys(fx.inner.project, "plan:")
        .await
        .expect("keys");
    assert!(keys.is_empty(), "{keys:?}");
}

#[tokio::test]
async fn other_project_chunks_are_untouched() {
    let fx = plan_fx().await;
    save_node(&fx, fx.inner.project, "Home node", "home body").await;
    let other = save_project(&fx.inner.deps, "OtherPlan", false).await;
    save_node(&fx, other, "Foreign node", "foreign body").await;
    fx.inner
        .service
        .index_plan(other)
        .await
        .expect("index other");
    let foreign = fx
        .inner
        .fakes
        .search
        .chunk_keys(other, "plan:")
        .await
        .expect("foreign");
    fx.inner
        .service
        .index_plan(fx.inner.project)
        .await
        .expect("index home");
    let still = fx
        .inner
        .fakes
        .search
        .chunk_keys(other, "plan:")
        .await
        .expect("still");
    assert_eq!(foreign, still);
}

#[tokio::test]
async fn without_plans_index_is_a_noop() {
    let fx = fixture().await;
    let written = fx.service.index_plan(fx.project).await.expect("index");
    assert_eq!(written, 0);
}
