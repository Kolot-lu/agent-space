//! `/ui` `GetTaskContext`: snapshot after deliver, live rebuild, foreign project.

use super::*;
use kas_app::testing::sample_worker;
use kas_app::{ProjectScope, TaskService};
use kas_domain::{AgentId, ProjectId as DomainProjectId, RoleName, Task, TaskTitle};
use kas_protocol::{
    Command, CommandOutput, ErrorCode, Outcome, ProjectId, RequestId, TaskContextKind,
    TaskContextView,
};

#[tokio::test]
async fn get_task_context_returns_snapshot_live_and_not_found() {
    let (mut socket, ui) = connect_welcomed("secret").await;
    let git_home = make_git_dir();
    let git_away = make_git_dir();
    let home = create_project(
        &mut socket,
        "Context home",
        git_home.path().to_string_lossy().into_owned(),
    )
    .await;
    let away = create_project(
        &mut socket,
        "Context away",
        git_away.path().to_string_lossy().into_owned(),
    )
    .await;
    let home_id: DomainProjectId = home.as_str().parse().expect("project");
    let from = save_agent(&ui, home_id, "coord").await;
    let to = save_agent(&ui, home_id, "worker").await;
    let tasks = TaskService::new(ui.deps.clone());
    let assigned = create_task(&tasks, home_id, "Ship it").await;
    ui.context
        .deliver(ProjectScope::Owner, assigned.id(), to, from)
        .await
        .expect("deliver");

    let view = load_context(&mut socket, 10, home.clone(), assigned.id(), false)
        .await
        .expect("snapshot");
    assert_eq!(view.kind, TaskContextKind::AtStart);
    assert_eq!(
        view.agent_id.as_ref().map(kas_protocol::AgentId::as_str),
        Some(to.to_string().as_str())
    );

    let fresh = create_task(&tasks, home_id, "Later").await;
    assert!(
        load_context(&mut socket, 11, home.clone(), fresh.id(), false)
            .await
            .is_none()
    );

    let live = load_context(&mut socket, 12, home, fresh.id(), true)
        .await
        .expect("live pack");
    assert_eq!(live.kind, TaskContextKind::Live);
    assert!(live.agent_id.is_none());
    assert!(live.delivered_at.is_none());

    assert_foreign_not_found(&mut socket, away, assigned.id()).await;
}

async fn create_task(tasks: &TaskService, project: DomainProjectId, title: &str) -> Task {
    tasks
        .create(
            project,
            TaskTitle::new(title).expect("title"),
            kas_domain::TaskSpec::default(),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("create")
}

async fn load_context(
    socket: &mut kas_server::testing::WsStream,
    id: u32,
    project_id: ProjectId,
    task: kas_domain::TaskId,
    live: bool,
) -> Option<TaskContextView> {
    send_request(
        socket,
        RequestId(id),
        Command::GetTaskContext {
            project_id,
            task_id: kas_protocol::TaskId::new(task.to_string()),
            live,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::TaskContext { context },
    } = expect_success(socket, RequestId(id)).await
    else {
        panic!("expected TaskContext");
    };
    context
}

async fn assert_foreign_not_found(
    socket: &mut kas_server::testing::WsStream,
    project_id: ProjectId,
    task: kas_domain::TaskId,
) {
    send_request(
        socket,
        RequestId(13),
        Command::GetTaskContext {
            project_id,
            task_id: kas_protocol::TaskId::new(task.to_string()),
            live: false,
        },
    )
    .await;
    let Outcome::Failure { error } = expect_success(socket, RequestId(13)).await else {
        panic!("expected not found");
    };
    assert_eq!(error.code, ErrorCode::NotFound);
}

async fn save_agent(ui: &UiHarness, project: DomainProjectId, name: &str) -> AgentId {
    let id = AgentId::from_uuid(ui.deps.ids.next_uuid());
    let agent = sample_worker(id, project, name);
    ui.deps.agents.save(&agent).await.expect("agent");
    id
}
