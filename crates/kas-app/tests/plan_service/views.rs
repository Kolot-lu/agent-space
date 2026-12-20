use super::*;
use kas_app::Clock;
use kas_domain::{Estimate, NodeStatus, TaskCommand, TaskSize};

async fn seed_rollup_tree(fx: &Fixture) -> (PlanNode, PlanNode, PlanNode, PlanNode, PlanNode) {
    let product = upsert(fx, PlanNodeKind::Product, None, "Product").await;
    let area_a = upsert(fx, PlanNodeKind::Area, Some(product.id()), "A").await;
    let area_b = upsert(fx, PlanNodeKind::Area, Some(product.id()), "B").await;
    let a1 = upsert(fx, PlanNodeKind::Feature, Some(area_a.id()), "a1").await;
    let a2 = upsert(fx, PlanNodeKind::Feature, Some(area_a.id()), "a2").await;
    (product, area_a, area_b, a1, a2)
}

async fn linked_task(fx: &Fixture, title: &str, node: PlanNodeId, size: TaskSize, done: bool) {
    let task = make_task(fx, title).await;
    let mut stored = load_task(fx, task.id()).await;
    stored.set_nodes(vec![node]).expect("nodes");
    stored.set_estimate(Some(Estimate::Size(size)));
    stored
        .apply_at(TaskCommand::Start, fx.clock.now())
        .expect("start");
    if done {
        stored
            .apply_at(TaskCommand::SubmitForReview, fx.clock.now())
            .expect("review");
        stored
            .apply_at(TaskCommand::Approve, fx.clock.now())
            .expect("done");
    }
    save_task(fx, &stored).await;
}

#[tokio::test]
async fn overview_respects_depth_limit() {
    let fx = fixture("depth").await;
    let (product, area_a, _b, a1, _a2) = seed_rollup_tree(&fx).await;
    let root_only = fx.service.overview(fx.project, Some(0)).await.expect("d0");
    assert_eq!(root_only.nodes.len(), 1);
    assert_eq!(root_only.nodes[0].node.id(), product.id());
    let one = fx.service.overview(fx.project, Some(1)).await.expect("d1");
    let ids: Vec<_> = one.nodes.iter().map(|view| view.node.id()).collect();
    assert!(ids.contains(&product.id()));
    assert!(ids.contains(&area_a.id()));
    assert!(!ids.contains(&a1.id()));
}

#[tokio::test]
async fn node_detail_has_breadcrumb_and_children() {
    let fx = fixture("detail").await;
    let (product, area_a, _b, a1, a2) = seed_rollup_tree(&fx).await;
    let detail = fx
        .service
        .node(fx.project, area_a.id())
        .await
        .expect("node");
    let crumbs: Vec<_> = detail.breadcrumb.iter().map(|(id, _)| *id).collect();
    assert_eq!(crumbs, vec![product.id(), area_a.id()]);
    let children: Vec<_> = detail.children.iter().map(|view| view.node.id()).collect();
    assert!(children.contains(&a1.id()));
    assert!(children.contains(&a2.id()));
}

#[tokio::test]
async fn progress_matches_rollup_tree() {
    let fx = fixture("rollup").await;
    let (product, area_a, area_b, a1, a2) = seed_rollup_tree(&fx).await;
    linked_task(&fx, "done", a1.id(), TaskSize::S, true).await;
    linked_task(&fx, "wip", a2.id(), TaskSize::L, false).await;
    let report = fx.service.progress(fx.project).await.expect("progress");
    assert_eq!(report.product.status, NodeStatus::InProgress);
    assert_eq!(report.product.percent, 56);
    let overview = fx
        .service
        .overview(fx.project, None)
        .await
        .expect("overview");
    let by_id = |id| {
        overview
            .nodes
            .iter()
            .find(|view| view.node.id() == id)
            .expect("view")
            .progress
    };
    assert_eq!(by_id(a1.id()).percent, 100);
    assert_eq!(by_id(a1.id()).status, NodeStatus::Done);
    assert_eq!(by_id(a2.id()).percent, 50);
    assert_eq!(by_id(area_a.id()).percent, 56);
    assert_eq!(by_id(area_b.id()).status, NodeStatus::Empty);
    assert_eq!(by_id(product.id()).percent, 56);
}
