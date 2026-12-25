//! `/ui` `GetTaskTimeline`: started task round trip and unknown task.

use super::*;
use kas_app::{ProjectScope, TaskService};
use kas_domain::{RoleName, TaskCommand, TaskTitle};
use kas_protocol::{Command, CommandOutput, ErrorCode, Outcome, RequestId, TaskId};

#[tokio::test]
async fn get_task_timeline_round_trip_and_unknown_task() {
    let (mut socket, ui) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let project = create_project(
        &mut socket,
        "Timeline home",
        git.path().to_string_lossy().into_owned(),
    )
    .await;
    let project_id: kas_domain::ProjectId = project.as_str().parse().expect("project");
    let tasks = TaskService::new(ui.deps.clone());
    let task = tasks
        .create(
            project_id,
            TaskTitle::new("Ship it").expect("title"),
            kas_domain::TaskSpec::default(),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("create");
    tasks
        .apply(ProjectScope::Owner, task.id(), TaskCommand::Start)
        .await
        .expect("start");

    send_request(
        &mut socket,
        RequestId(20),
        Command::GetTaskTimeline {
            task: TaskId::new(task.id().to_string()),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::TaskTimeline { timeline },
    } = expect_success(&mut socket, RequestId(20)).await
    else {
        panic!("expected TaskTimeline");
    };
    assert_eq!(timeline.task.as_str(), task.id().to_string());
    assert!(timeline.from.is_some());

    send_request(
        &mut socket,
        RequestId(21),
        Command::GetTaskTimeline {
            task: TaskId::new("00000000-0000-0000-0000-000000000099"),
        },
    )
    .await;
    // Events (e.g. the automatic onboarding of the new project) may arrive first: skip them.
    match expect_success(&mut socket, RequestId(21)).await {
        Outcome::Failure { error } => assert_eq!(error.code, ErrorCode::NotFound),
        Outcome::Success { output } => panic!("expected not found, got {output:?}"),
    }
}
