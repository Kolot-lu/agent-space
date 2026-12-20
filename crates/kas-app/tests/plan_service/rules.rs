use super::*;
use kas_domain::{EdgeKind, PlanEdge, TaskSize};

#[tokio::test]
async fn parent_cycle_is_refused() {
    let fx = fixture("cycle-parent").await;
    let product = upsert(&fx, PlanNodeKind::Product, None, "Product").await;
    let area = upsert(&fx, PlanNodeKind::Area, Some(product.id()), "A").await;
    let parent = upsert(&fx, PlanNodeKind::Feature, Some(area.id()), "parent").await;
    let child = upsert(&fx, PlanNodeKind::Feature, Some(parent.id()), "child").await;
    let err = fx
        .service
        .upsert_node(
            fx.project,
            Some(parent.id()),
            input(PlanNodeKind::Feature, Some(child.id()), "parent"),
        )
        .await
        .expect_err("cycle");
    assert!(is_validation(&err), "{err:?}");
}

#[tokio::test]
async fn depends_on_cycle_is_refused() {
    let fx = fixture("cycle-edge").await;
    let product = upsert(&fx, PlanNodeKind::Product, None, "Product").await;
    let left = upsert(&fx, PlanNodeKind::Area, Some(product.id()), "A").await;
    let right = upsert(&fx, PlanNodeKind::Area, Some(product.id()), "B").await;
    fx.service
        .link(
            fx.project,
            PlanEdge {
                from: left.id(),
                to: right.id(),
                kind: EdgeKind::DependsOn,
            },
        )
        .await
        .expect("first edge");
    let err = fx
        .service
        .link(
            fx.project,
            PlanEdge {
                from: right.id(),
                to: left.id(),
                kind: EdgeKind::DependsOn,
            },
        )
        .await
        .expect_err("cycle");
    assert!(is_validation(&err), "{err:?}");
}

#[tokio::test]
async fn delete_with_children_without_cascade_is_refused() {
    let fx = fixture("delete-kids").await;
    let product = upsert(&fx, PlanNodeKind::Product, None, "Product").await;
    let _area = upsert(&fx, PlanNodeKind::Area, Some(product.id()), "A").await;
    let err = fx
        .service
        .delete_node(fx.project, product.id(), false)
        .await
        .expect_err("children");
    assert!(is_validation(&err), "{err:?}");
}

#[tokio::test]
async fn phase_insert_at_one_renumbers() {
    let fx = fixture("phase-shift").await;
    fx.service
        .upsert_phase(fx.project, None, phase_input(None, "one"))
        .await
        .expect("phase 1");
    fx.service
        .upsert_phase(fx.project, None, phase_input(None, "two"))
        .await
        .expect("phase 2");
    fx.service
        .upsert_phase(fx.project, None, phase_input(Some(1), "inserted"))
        .await
        .expect("insert");
    let phases = fx.plans.phases(fx.project).await.expect("phases");
    let numbers: Vec<(u32, String)> = phases
        .iter()
        .map(|phase| (phase.number(), phase.name().to_owned()))
        .collect();
    assert_eq!(
        numbers,
        vec![(1, "inserted".into()), (2, "one".into()), (3, "two".into())]
    );
}

#[tokio::test]
async fn product_root_is_created_once() {
    let fx = fixture("root-once").await;
    let missing = PlanNodeId::from_uuid(uuid::Uuid::from_u128(99));
    let err = fx
        .service
        .upsert_node(
            fx.project,
            None,
            input(PlanNodeKind::Area, Some(missing), "A"),
        )
        .await
        .expect_err("missing parent");
    assert!(is_not_found(&err), "{err:?}");
    let nodes = fx.plans.nodes(fx.project).await.expect("nodes");
    let products: Vec<_> = nodes
        .iter()
        .filter(|node| node.kind() == PlanNodeKind::Product)
        .collect();
    assert_eq!(products.len(), 1);
    assert_eq!(products[0].title(), "root-once");
    let err = fx
        .service
        .upsert_node(
            fx.project,
            None,
            input(PlanNodeKind::Area, Some(missing), "B"),
        )
        .await
        .expect_err("still missing");
    assert!(is_not_found(&err), "{err:?}");
    let nodes = fx.plans.nodes(fx.project).await.expect("nodes again");
    assert_eq!(
        nodes
            .iter()
            .filter(|node| node.kind() == PlanNodeKind::Product)
            .count(),
        1
    );
}

#[tokio::test]
async fn sibling_order_stays_stable_when_adding() {
    let fx = fixture("order").await;
    let product = upsert(&fx, PlanNodeKind::Product, None, "Product").await;
    let first = upsert(&fx, PlanNodeKind::Area, Some(product.id()), "A").await;
    let second = upsert(&fx, PlanNodeKind::Area, Some(product.id()), "B").await;
    let third = upsert(&fx, PlanNodeKind::Area, Some(product.id()), "C").await;
    assert_eq!(first.order(), 0);
    assert_eq!(second.order(), 1);
    assert_eq!(third.order(), 2);
    let reloaded = fx.plans.nodes(fx.project).await.expect("nodes");
    let order_of = |id| {
        reloaded
            .iter()
            .find(|node| node.id() == id)
            .expect("node")
            .order()
    };
    assert_eq!(order_of(first.id()), 0);
    assert_eq!(order_of(second.id()), 1);
}

#[tokio::test]
async fn cascade_delete_clears_task_links() {
    let fx = fixture("cascade").await;
    let product = upsert(&fx, PlanNodeKind::Product, None, "Product").await;
    let area = upsert(&fx, PlanNodeKind::Area, Some(product.id()), "A").await;
    let feature = upsert(&fx, PlanNodeKind::Feature, Some(area.id()), "a1").await;
    let task = make_task(&fx, "work").await;
    let mut stored = load_task(&fx, task.id()).await;
    stored.set_nodes(vec![feature.id()]).expect("nodes");
    stored.set_estimate(Some(kas_domain::Estimate::Size(TaskSize::S)));
    save_task(&fx, &stored).await;
    let deleted = fx
        .service
        .delete_node(fx.project, area.id(), true)
        .await
        .expect("cascade");
    assert_eq!(deleted, 2);
    assert_eq!(load_task(&fx, task.id()).await.nodes(), []);
}

#[tokio::test]
async fn other_project_node_is_not_found_and_foreign_link_is_validation() {
    let fx = fixture("left").await;
    let git = tempfile::tempdir().expect("tempdir");
    kas_app::testing::write_bare_git_dir(git.path(), "main");
    let other = ProjectService::new(fx.deps.clone())
        .create(kas_app::testing::monogram_new_project(
            "right",
            git.path().to_path_buf(),
        ))
        .await
        .expect("other project");
    let product = upsert(&fx, PlanNodeKind::Product, None, "Product").await;
    let err = fx
        .service
        .node(other.id(), product.id())
        .await
        .expect_err("foreign node");
    assert!(is_not_found(&err), "{err:?}");

    let right_product = fx
        .service
        .upsert_node(
            other.id(),
            None,
            input(PlanNodeKind::Product, None, "Product"),
        )
        .await
        .expect("other product node");
    let task = make_task(&fx, "link").await;
    let mut stored = load_task(&fx, task.id()).await;
    stored.set_nodes(vec![right_product.id()]).expect("nodes");
    save_task(&fx, &stored).await;
    let err = fx
        .service
        .progress(fx.project)
        .await
        .expect_err("foreign link");
    assert!(is_validation(&err), "{err:?}");
}

#[tokio::test]
async fn delete_phase_with_tasks_without_reassign_is_refused() {
    let fx = fixture("phase-tasks").await;
    let phase = fx
        .service
        .upsert_phase(fx.project, None, phase_input(None, "one"))
        .await
        .expect("phase");
    let task = make_task(&fx, "work").await;
    let mut stored = load_task(&fx, task.id()).await;
    stored.set_phase(Some(phase.id()));
    save_task(&fx, &stored).await;
    let err = fx
        .service
        .delete_phase(fx.project, phase.id(), None)
        .await
        .expect_err("tasks");
    assert!(is_validation(&err), "{err:?}");
}
