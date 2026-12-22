//! `/ui` merge-queue commands, event delivery and project scoping.

use super::*;
use kas_app::{MergeQueueRepo, TaskService};
use kas_domain::{
    MergeEntry, MergeEntryId, MergeFailure, MergeStep, NewMergeEntry, ProjectId as DomainProject,
    RoleName, TaskSpec, TaskTitle,
};
use kas_protocol::{MergeCheckDto, ProjectId, TaskId};
use std::str::FromStr;
use std::time::Duration;
use time::OffsetDateTime;
use uuid::Uuid;

#[tokio::test]
async fn merge_queue_lists_empty_then_after_seed() {
    let started = start_queue_project().await;
    let (mut ws, harness, project, _git) = started;
    assert_eq!(listed_queue(&mut ws, &project, 10).await, 0);
    let repo = first_repo(&mut ws, &project).await;
    set_fmt_check(&mut ws, &project, repo).await;
    let task = seed_task(&harness, &project).await;
    seed_entry(&harness, &project, task, MergeStep::Queued).await;
    assert_eq!(listed_queue(&mut ws, &project, 12).await, 1);
}

#[tokio::test]
async fn merge_queue_cancel_emits_event_and_retry_returns_queued() {
    let (mut ws, harness, project, _git) = start_queue_project().await;
    let task = seed_task(&harness, &project).await;
    seed_entry(&harness, &project, task, MergeStep::Queued).await;
    send_request(
        &mut ws,
        RequestId(13),
        Command::CancelMerge {
            task: TaskId::new(task.to_string()),
        },
    )
    .await;
    wait_cancel_done_and_event(&mut ws, RequestId(13)).await;
    let blocked = seed_entry(
        &harness,
        &project,
        task,
        MergeStep::Blocked {
            reason: MergeFailure::TargetMoving,
        },
    )
    .await;
    send_request(
        &mut ws,
        RequestId(14),
        Command::RetryMerge {
            entry: kas_protocol::MergeEntryId::new(blocked.id().to_string()),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::MergeEntry { entry: retried },
    } = expect_success(&mut ws, RequestId(14)).await
    else {
        panic!("expected retried entry");
    };
    assert_eq!(retried.step, kas_protocol::MergeStepDto::Queued);
}

#[tokio::test]
async fn merge_queue_unknown_project_and_entry_are_not_found() {
    let (mut ws, _) = connect_welcomed("tok").await;
    send_request(
        &mut ws,
        RequestId(15),
        Command::GetMergeQueue {
            project: ProjectId::new(Uuid::from_u128(99).to_string()),
        },
    )
    .await;
    expect_not_found(&mut ws, RequestId(15)).await;
    send_request(
        &mut ws,
        RequestId(16),
        Command::RetryMerge {
            entry: kas_protocol::MergeEntryId::new(Uuid::from_u128(77).to_string()),
        },
    )
    .await;
    expect_not_found(&mut ws, RequestId(16)).await;
}

async fn listed_queue(
    ws: &mut kas_server::testing::WsStream,
    project: &ProjectId,
    id: u32,
) -> usize {
    send_request(
        ws,
        RequestId(id),
        Command::GetMergeQueue {
            project: project.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::MergeQueue { entries },
    } = expect_success(ws, RequestId(id)).await
    else {
        panic!("expected merge queue");
    };
    entries.len()
}

async fn set_fmt_check(
    ws: &mut kas_server::testing::WsStream,
    project: &ProjectId,
    repo: kas_protocol::RepoId,
) {
    send_request(
        ws,
        RequestId(11),
        Command::SetMergeChecks {
            project: project.clone(),
            repo,
            checks: vec![MergeCheckDto {
                name: "fmt".into(),
                argv: vec!["true".into()],
            }],
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Repo { repo: updated },
    } = expect_success(ws, RequestId(11)).await
    else {
        panic!("expected repo");
    };
    assert_eq!(updated.merge_checks.len(), 1);
}

async fn create_project(ws: &mut kas_server::testing::WsStream, path: String) -> ProjectId {
    send_request(
        ws,
        RequestId(1),
        Command::CreateProject {
            name: "Queue".into(),
            path,
            description: None,
            icon: None,
        },
    )
    .await;
    expect_project_response(ws, RequestId(1)).await
}

async fn first_repo(
    ws: &mut kas_server::testing::WsStream,
    project: &ProjectId,
) -> kas_protocol::RepoId {
    send_request(ws, RequestId(2), Command::ListProjects).await;
    let Outcome::Success {
        output: CommandOutput::Projects { projects },
    } = expect_success(ws, RequestId(2)).await
    else {
        panic!("expected projects");
    };
    projects
        .into_iter()
        .find(|item| item.id == *project)
        .expect("project")
        .repos[0]
        .id
        .clone()
}

async fn seed_task(harness: &UiHarness, project: &ProjectId) -> kas_domain::TaskId {
    let tasks = TaskService::new(harness.deps.clone());
    tasks
        .create(
            DomainProject::from_str(project.as_str()).expect("project"),
            TaskTitle::new("Queued").expect("title"),
            TaskSpec::default(),
            RoleName::new("core").expect("role"),
        )
        .await
        .expect("create")
        .id()
}

async fn seed_entry(
    harness: &UiHarness,
    project: &ProjectId,
    task: kas_domain::TaskId,
    step: MergeStep,
) -> MergeEntry {
    let project = DomainProject::from_str(project.as_str()).expect("project");
    let loaded = harness
        .deps
        .projects
        .get(project)
        .await
        .expect("load")
        .expect("project");
    let repo = &loaded.repos()[0];
    let mut entry = MergeEntry::new(NewMergeEntry {
        id: MergeEntryId::from_uuid(harness.deps.ids.next_uuid()),
        project,
        task,
        repo: repo.id(),
        repo_name: repo.name().to_string(),
        branch: "kas/p/w".into(),
        target: "main".into(),
        now: OffsetDateTime::UNIX_EPOCH,
    })
    .expect("entry");
    if matches!(step, MergeStep::Blocked { .. }) {
        entry
            .advance_to(MergeStep::Updating, OffsetDateTime::UNIX_EPOCH)
            .expect("updating");
        entry
            .advance_to(step, OffsetDateTime::UNIX_EPOCH)
            .expect("blocked");
    }
    harness.merge_entries.insert(&entry).await.expect("insert");
    entry
}

async fn wait_cancel_done_and_event(ws: &mut kas_server::testing::WsStream, id: RequestId) {
    let mut done = false;
    let mut changed = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while !(done && changed) {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        let Some(frame) = recv_server_timeout(ws, remaining).await else {
            panic!("missing cancel response or merge_queue_changed");
        };
        match frame {
            ServerMessage::Response {
                id: got,
                outcome:
                    Outcome::Success {
                        output: CommandOutput::Done,
                    },
            } if got == id => done = true,
            ServerMessage::Event {
                event: Event::MergeQueueChanged { entry, .. },
            } if entry.step == kas_protocol::MergeStepDto::Cancelled => changed = true,
            ServerMessage::Event { .. } => {}
            other => panic!("unexpected frame {other:?}"),
        }
    }
}

async fn start_queue_project() -> (
    kas_server::testing::WsStream,
    kas_server::testing::UiHarness,
    ProjectId,
    tempfile::TempDir,
) {
    let (ws, harness) = connect_welcomed("tok").await;
    let git = make_git_dir();
    let mut ws = ws;
    let project = create_project(&mut ws, git.path().to_string_lossy().into_owned()).await;
    (ws, harness, project, git)
}

async fn expect_not_found(ws: &mut kas_server::testing::WsStream, id: RequestId) {
    let mut response = None;
    while response.is_none() {
        match recv_server(ws).await {
            ServerMessage::Event { .. } => {}
            ServerMessage::Response { id: got, outcome } => {
                response = Some((got, outcome));
            }
            other => panic!("expected not found, got {other:?}"),
        }
    }
    let Some((got, Outcome::Failure { error })) = response else {
        panic!("expected failure response");
    };
    assert_eq!(got, id);
    assert_eq!(error.code, ErrorCode::NotFound);
}
