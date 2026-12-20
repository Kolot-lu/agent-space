//! `/ui` `GetOverlaps` returns overlapping active tasks.

use super::*;
use kas_app::TaskService;
use kas_domain::{
    Agent, AgentId, AgentKind, AgentName, AgentWorkspace, PermissionMode,
    ProjectId as DomainProject, RoleName, TaskCommand, TaskSpec, TaskTitle,
};
use kas_protocol::ProjectId;
use std::path::PathBuf;
use std::str::FromStr;

#[tokio::test]
async fn get_overlaps_returns_shared_declared_paths() {
    let harness = serve("tok").await;
    let mut ws = connect(&harness.url).await;
    send_client(&mut ws, &hello("tok", PROTOCOL_VERSION)).await;
    expect_welcome(&mut ws).await;
    let git = make_git_dir();
    create_project_and_await_list(
        &mut ws,
        "Overlap",
        git.path().to_string_lossy().into_owned(),
        RequestId(1),
        RequestId(2),
        true,
    )
    .await;
    send_request(&mut ws, RequestId(3), Command::ListProjects).await;
    let Outcome::Success {
        output: CommandOutput::Projects { projects },
    } = expect_success(&mut ws, RequestId(3)).await
    else {
        panic!("expected projects");
    };
    let project = projects
        .into_iter()
        .find(|item| item.name == "Overlap")
        .expect("project");
    seed_overlap(&harness, &project.id).await;
    send_request(
        &mut ws,
        RequestId(4),
        Command::GetOverlaps {
            project_id: project.id.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Overlaps { overlaps },
    } = expect_success(&mut ws, RequestId(4)).await
    else {
        panic!("expected overlaps");
    };
    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].paths, vec!["shared.rs".to_owned()]);
}

async fn seed_overlap(harness: &UiHarness, project: &ProjectId) {
    let project = DomainProject::from_str(project.as_str()).expect("project id");
    let worker_a = place_worker(harness, project, "ann").await;
    let worker_b = place_worker(harness, project, "bob").await;
    begin_shared(harness, project, "Alpha", worker_a).await;
    begin_shared(harness, project, "Beta", worker_b).await;
}

async fn place_worker(harness: &UiHarness, project: DomainProject, name: &str) -> AgentId {
    let id = AgentId::from_uuid(harness.deps.ids.next_uuid());
    let model = kas_app::testing::sample_model();
    let role = RoleName::new("core").expect("worker role");
    let mut worker = Agent::new(
        id,
        project,
        AgentName::new(name).expect("worker name"),
        role,
        AgentKind::Worker,
        model,
        PermissionMode::Manual,
    );
    worker.set_workspace(AgentWorkspace::InPlace {
        cwd: PathBuf::from("/inplace"),
    });
    harness.deps.agents.save(&worker).await.expect("save");
    worker.id()
}

async fn begin_shared(harness: &UiHarness, project: DomainProject, title: &str, agent: AgentId) {
    let tasks = TaskService::new(harness.deps.clone());
    let spec = TaskSpec {
        files: vec!["shared.rs".to_owned()],
        ..TaskSpec::default()
    };
    let created = tasks
        .create(
            project,
            TaskTitle::new(title).expect("title"),
            spec,
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("create");
    tasks
        .assign(kas_app::ProjectScope::Owner, created.id(), Some(agent))
        .await
        .expect("assign");
    tasks
        .apply(
            kas_app::ProjectScope::Owner,
            created.id(),
            TaskCommand::Start,
        )
        .await
        .expect("start");
}
