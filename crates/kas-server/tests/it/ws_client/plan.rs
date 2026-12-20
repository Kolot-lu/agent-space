//! `/ui` plan commands: tree edits, overview, layout and change events.

use super::*;
use kas_domain::{RoleName, Task, TaskId as DomainTaskId, TaskSpec, TaskTitle};
use kas_protocol::{
    Confidence, Estimate, NodeStatus, PlanNodeId, PlanNodeInput, PlanNodeKind, PlanOverview,
    PlanPhase, PlanPhaseInput, TaskSize,
};
use std::time::Duration;
use uuid::Uuid;

struct PlanEnv {
    ws: kas_server::testing::WsStream,
    harness: UiHarness,
    _git_a: tempfile::TempDir,
    _git_b: tempfile::TempDir,
    project: kas_protocol::ProjectId,
    other: kas_protocol::ProjectId,
}

#[tokio::test]
async fn plan_tree_overview_layout_and_foreign_node() {
    let mut env = setup_plan_projects().await;
    let module = build_tree(&mut env).await;
    let phase = upsert_phase(&mut env.ws, &env.project).await;
    set_module_task(&mut env, &module, &phase).await;
    let overview = load_overview(&mut env.ws, &env.project).await;
    assert_overview(&overview);
    assert_layout(&mut env.ws, &env.project, overview.nodes.len()).await;
    assert_foreign_not_found(&mut env.ws, &env.other, module.id).await;
}

#[tokio::test]
async fn plan_changed_arrives_after_a_mutation() {
    let (mut ws, _harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let project = create_project(
        &mut ws,
        "Plan Ev",
        git.path().to_string_lossy().into_owned(),
    )
    .await;
    send_request(
        &mut ws,
        RequestId(20),
        Command::UpsertPlanNode {
            project_id: project.clone(),
            node_id: None,
            input: input(PlanNodeKind::Product, None, "Product"),
        },
    )
    .await;
    await_plan_changed(&mut ws, &project).await;
}

async fn setup_plan_projects() -> PlanEnv {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git_a = make_git_dir();
    let git_b = make_git_dir();
    let project = create_project(
        &mut ws,
        "Plan A",
        git_a.path().to_string_lossy().into_owned(),
    )
    .await;
    let other = create_project(
        &mut ws,
        "Plan B",
        git_b.path().to_string_lossy().into_owned(),
    )
    .await;
    PlanEnv {
        ws,
        harness,
        _git_a: git_a,
        _git_b: git_b,
        project,
        other,
    }
}

async fn build_tree(env: &mut PlanEnv) -> kas_protocol::PlanNode {
    let product = upsert_node(
        &mut env.ws,
        10,
        &env.project,
        None,
        PlanNodeKind::Product,
        None,
        "Product",
    )
    .await;
    let area = upsert_node(
        &mut env.ws,
        11,
        &env.project,
        None,
        PlanNodeKind::Area,
        Some(product.id.clone()),
        "Area",
    )
    .await;
    upsert_node(
        &mut env.ws,
        12,
        &env.project,
        None,
        PlanNodeKind::Module,
        Some(area.id.clone()),
        "Module",
    )
    .await
}

async fn upsert_phase(
    ws: &mut kas_server::testing::WsStream,
    project: &kas_protocol::ProjectId,
) -> PlanPhase {
    send_request(
        ws,
        RequestId(13),
        Command::UpsertPlanPhase {
            project_id: project.clone(),
            phase_id: None,
            input: PlanPhaseInput {
                number: Some(1),
                name: "P1".into(),
                goal: "ship".into(),
                exit_criteria: vec!["done".into()],
            },
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::PlanPhase { phase },
    } = expect_success(ws, RequestId(13)).await
    else {
        panic!("expected PlanPhase");
    };
    phase
}

async fn set_module_task(env: &mut PlanEnv, module: &kas_protocol::PlanNode, phase: &PlanPhase) {
    let task_id = seed_task(&env.harness, &env.project).await;
    send_request(
        &mut env.ws,
        RequestId(14),
        Command::SetTaskPlan {
            project_id: env.project.clone(),
            task_id: kas_protocol::TaskId::new(task_id.to_string()),
            phase_id: Some(phase.id.clone()),
            node_ids: vec![module.id.clone()],
            estimate: Some(Estimate::Size(TaskSize::M)),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Task { task },
    } = expect_success(&mut env.ws, RequestId(14)).await
    else {
        panic!("expected Task");
    };
    assert_eq!(
        task.phase_id.as_ref().map(kas_protocol::PhaseId::as_str),
        Some(phase.id.as_str())
    );
}

async fn load_overview(
    ws: &mut kas_server::testing::WsStream,
    project: &kas_protocol::ProjectId,
) -> PlanOverview {
    send_request(
        ws,
        RequestId(15),
        Command::GetPlanOverview {
            project_id: project.clone(),
            depth: None,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::PlanOverview { overview },
    } = expect_success(ws, RequestId(15)).await
    else {
        panic!("expected PlanOverview");
    };
    overview
}

fn assert_overview(overview: &PlanOverview) {
    assert_eq!(overview.nodes.len(), 3);
    assert!(
        overview
            .nodes
            .iter()
            .any(|view| view.progress.tasks_total >= 1)
    );
    let forecast = overview
        .product_forecast
        .as_ref()
        .expect("product forecast");
    assert_eq!(forecast.confidence, Confidence::Low);
    assert_eq!(overview.product.status, NodeStatus::Todo);
}

async fn assert_layout(
    ws: &mut kas_server::testing::WsStream,
    project: &kas_protocol::ProjectId,
    visible: usize,
) {
    send_request(
        ws,
        RequestId(16),
        Command::GetPlanLayout {
            project_id: project.clone(),
            collapsed: Vec::new(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::PlanLayout { layout },
    } = expect_success(ws, RequestId(16)).await
    else {
        panic!("expected PlanLayout");
    };
    assert_eq!(layout.boxes.len(), visible);
}

async fn assert_foreign_not_found(
    ws: &mut kas_server::testing::WsStream,
    other: &kas_protocol::ProjectId,
    node_id: PlanNodeId,
) {
    send_request(
        ws,
        RequestId(17),
        Command::GetPlanNode {
            project_id: other.clone(),
            node_id,
        },
    )
    .await;
    match expect_success(ws, RequestId(17)).await {
        Outcome::Failure { error } => assert_eq!(error.code, ErrorCode::NotFound),
        Outcome::Success { .. } => panic!("expected not found"),
    }
}

async fn await_plan_changed(
    ws: &mut kas_server::testing::WsStream,
    project: &kas_protocol::ProjectId,
) {
    let mut saw_ok = false;
    let mut saw_event = false;
    for _ in 0..20 {
        match recv_server_timeout(ws, Duration::from_secs(2)).await {
            Some(ServerMessage::Response {
                id: RequestId(20),
                outcome: Outcome::Success { .. },
            }) => saw_ok = true,
            Some(ServerMessage::Event {
                event: Event::PlanChanged { project: changed },
            }) if changed == *project => saw_event = true,
            Some(_) => {}
            None => break,
        }
        if saw_ok && saw_event {
            break;
        }
    }
    assert!(saw_ok, "upsert response");
    assert!(saw_event, "PlanChanged event");
}

async fn upsert_node(
    ws: &mut kas_server::testing::WsStream,
    id: u32,
    project: &kas_protocol::ProjectId,
    node_id: Option<PlanNodeId>,
    kind: PlanNodeKind,
    parent: Option<PlanNodeId>,
    title: &str,
) -> kas_protocol::PlanNode {
    send_request(
        ws,
        RequestId(id),
        Command::UpsertPlanNode {
            project_id: project.clone(),
            node_id,
            input: input(kind, parent, title),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::PlanNode { node },
    } = expect_success(ws, RequestId(id)).await
    else {
        panic!("expected PlanNode");
    };
    node
}

fn input(kind: PlanNodeKind, parent: Option<PlanNodeId>, title: &str) -> PlanNodeInput {
    PlanNodeInput {
        kind,
        title: title.into(),
        description: format!("{title} node"),
        stack: vec!["rust".into()],
        paths: Vec::new(),
        decisions: Vec::new(),
        parent,
        repo: None,
        order: Some(0),
    }
}

async fn seed_task(harness: &UiHarness, project: &kas_protocol::ProjectId) -> DomainTaskId {
    let project_id = project.as_str().parse().expect("project");
    let id = DomainTaskId::from_uuid(Uuid::from_u128(42));
    let task = Task::new(
        id,
        project_id,
        TaskTitle::new("Ship module").expect("title"),
        TaskSpec::default(),
        RoleName::new("core").expect("role"),
    );
    harness.deps.tasks.save(&task).await.expect("save task");
    id
}
