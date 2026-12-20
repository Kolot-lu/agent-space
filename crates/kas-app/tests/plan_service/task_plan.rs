use super::*;
use kas_app::TaskPlanInput;
use kas_domain::{Estimate, TaskSize};

#[tokio::test]
async fn product_forecast_covers_open_tasks_without_a_phase() {
    let fx = fixture("product-forecast").await;
    let empty = fx.service.progress(fx.project).await.expect("empty");
    assert!(empty.product_forecast.is_none());
    let overview = fx
        .service
        .overview(fx.project, None)
        .await
        .expect("overview");
    assert!(overview.product_forecast.is_none());

    let _open = make_task(&fx, "unphased").await;
    let report = fx.service.progress(fx.project).await.expect("progress");
    let forecast = report.product_forecast.expect("forecast");
    assert!(forecast.p50_hours > 0.0);
    let overview = fx
        .service
        .overview(fx.project, None)
        .await
        .expect("overview");
    assert_eq!(overview.product_forecast, report.product_forecast);
}

#[tokio::test]
async fn set_task_plan_sets_and_clears_phase_nodes_and_estimate() {
    let fx = fixture("set-plan").await;
    let product = upsert(&fx, PlanNodeKind::Product, None, "Product").await;
    let phase = fx
        .service
        .upsert_phase(fx.project, None, phase_input(None, "Build"))
        .await
        .expect("phase");
    let task = make_task(&fx, "work").await;
    fx.clock.advance(std::time::Duration::from_millis(250));
    let before = plan_changed_count(&fx.bus, fx.project);
    let saved = fx
        .service
        .set_task_plan(
            fx.project,
            task.id(),
            TaskPlanInput {
                phase: Some(phase.id()),
                nodes: vec![product.id()],
                estimate: Some(Estimate::Size(TaskSize::M)),
            },
        )
        .await
        .expect("set");
    assert_eq!(saved.phase_id(), Some(phase.id()));
    assert_eq!(saved.nodes(), &[product.id()]);
    assert_eq!(saved.estimate(), Some(Estimate::Size(TaskSize::M)));
    assert!(plan_changed_count(&fx.bus, fx.project) > before);

    let cleared = fx
        .service
        .set_task_plan(
            fx.project,
            task.id(),
            TaskPlanInput {
                phase: None,
                nodes: Vec::new(),
                estimate: None,
            },
        )
        .await
        .expect("clear");
    assert_eq!(cleared.phase_id(), None);
    assert_eq!(cleared.nodes(), []);
    assert_eq!(cleared.estimate(), None);
}

#[tokio::test]
async fn set_task_plan_refuses_another_projects_node() {
    let fx = fixture("foreign-node").await;
    let task = make_task(&fx, "work").await;
    let other_git = tempfile::tempdir().expect("tempdir");
    kas_app::testing::write_bare_git_dir(other_git.path(), "main");
    let other = ProjectService::new(fx.deps.clone())
        .create(kas_app::testing::monogram_new_project(
            "Other",
            other_git.path().to_path_buf(),
        ))
        .await
        .expect("other");
    let foreign = fx
        .service
        .upsert_node(
            other.id(),
            None,
            input(PlanNodeKind::Product, None, "Other"),
        )
        .await
        .expect("foreign");
    let err = fx
        .service
        .set_task_plan(
            fx.project,
            task.id(),
            TaskPlanInput {
                phase: None,
                nodes: vec![foreign.id()],
                estimate: None,
            },
        )
        .await
        .expect_err("foreign");
    assert!(is_not_found(&err), "{err:?}");
}
