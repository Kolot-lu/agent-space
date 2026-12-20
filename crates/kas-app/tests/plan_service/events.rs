use super::*;
use kas_app::{AppEvent, BroadcastEventBus};
use kas_domain::TaskCommand;
use std::time::Duration;

fn plan_changed_count(bus: &RecordingEventBus, project: ProjectId) -> usize {
    bus.published()
        .into_iter()
        .filter(
            |event| matches!(event, AppEvent::PlanChanged { project: seen } if *seen == project),
        )
        .count()
}

async fn started_linked_task(
    name: &str,
    link_before_listener: bool,
) -> (
    Arc<dyn kas_app::EventBus>,
    TaskService,
    TaskId,
    ProjectId,
    PlanService,
) {
    let bus = BroadcastEventBus::shared(64);
    let (deps, clock, _git, project) =
        clocked_deps(name, Arc::clone(&bus), Arc::new(FakeConnector::new()), None).await;
    let plans = Arc::new(FakePlanRepo::new());
    let bootstrap = PlanService::new(deps.clone(), Arc::clone(&plans) as Arc<dyn PlanRepo>);
    let product = bootstrap
        .upsert_node(project, None, input(PlanNodeKind::Product, None, "Product"))
        .await
        .expect("product");
    let tasks = TaskService::new(deps.clone());
    let title = TaskTitle::new("linked").expect("title");
    let role = RoleName::new("core").expect("role");
    let task = tasks
        .create(project, title, TaskSpec::default(), role)
        .await
        .expect("task");
    link_nodes(&deps, task.id(), vec![product.id()]).await;
    let service = if link_before_listener {
        drop(bootstrap);
        PlanService::new(deps, plans as Arc<dyn PlanRepo>)
    } else {
        bootstrap
    };
    tokio::task::yield_now().await;
    clock.advance(Duration::from_millis(250));
    (bus, tasks, task.id(), project, service)
}

#[tokio::test]
async fn plan_changed_once_per_burst_then_again_after_window() {
    let fx = fixture("burst").await;
    let product = upsert(&fx, PlanNodeKind::Product, None, "Product").await;
    assert_eq!(plan_changed_count(&fx.bus, fx.project), 1);
    let _area = upsert(&fx, PlanNodeKind::Area, Some(product.id()), "A").await;
    assert_eq!(plan_changed_count(&fx.bus, fx.project), 1);
    fx.clock.advance(Duration::from_millis(250));
    let _other = upsert(&fx, PlanNodeKind::Area, Some(product.id()), "B").await;
    assert_eq!(plan_changed_count(&fx.bus, fx.project), 2);
}

#[tokio::test]
async fn burst_emits_leading_then_trailing_after_window() {
    let fx = fixture("trail").await;
    let product = upsert(&fx, PlanNodeKind::Product, None, "Product").await;
    for title in ["A", "B"] {
        let _ = upsert(&fx, PlanNodeKind::Area, Some(product.id()), title).await;
    }
    assert_eq!(plan_changed_count(&fx.bus, fx.project), 1);
    fx.clock.advance(Duration::from_millis(250));
    fx.delay.release();
    let arrived = tokio::time::timeout(Duration::from_secs(1), async {
        loop {
            if plan_changed_count(&fx.bus, fx.project) == 2 {
                return;
            }
            tokio::task::yield_now().await;
        }
    })
    .await;
    assert!(arrived.is_ok(), "trailing PlanChanged after the window");
    assert_eq!(plan_changed_count(&fx.bus, fx.project), 2);
}

#[tokio::test]
async fn linked_task_status_change_publishes_plan_changed() {
    let (bus, tasks, id, project, service) = started_linked_task("task-event", false).await;
    tasks.apply(id, TaskCommand::Start).await.expect("start");
    wait_plan_changed(&bus, project).await;
    let _ = service;
}

#[tokio::test]
async fn first_linked_status_after_service_start_publishes_plan_changed() {
    let (bus, tasks, id, project, service) = started_linked_task("first-seen", true).await;
    tasks.apply(id, TaskCommand::Start).await.expect("start");
    wait_plan_changed(&bus, project).await;
    let _ = service;
}
