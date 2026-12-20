//! `/ui` `list_feed` / `list_reports` round trips and live feed/report events.

use super::*;
use kas_app::TaskService;
use kas_domain::{NewReport, ReportOutcome, RoleName, TaskTitle};
use kas_protocol::{Command, CommandOutput, ErrorCode, Event, FeedKind, Outcome, RequestId};
use std::time::Duration;

const UNKNOWN_PROJECT: &str = "00000000-0000-0000-0000-000000000099";

struct FeedFixture {
    ws: kas_server::testing::WsStream,
    harness: UiHarness,
    _git: tempfile::TempDir,
    project: kas_protocol::ProjectId,
    domain_project: kas_domain::ProjectId,
    worker: kas_domain::AgentId,
}

async fn spawn_project() -> FeedFixture {
    let (ws, harness, git, agent) = connect_with_idle_agent("secret").await;
    FeedFixture {
        domain_project: agent.project_id.as_str().parse().expect("project id"),
        worker: parse_domain_agent_id(&agent.id),
        project: agent.project_id.clone(),
        ws,
        harness,
        _git: git,
    }
}

async fn post_status(fx: &FeedFixture, text: &str) -> kas_domain::FeedEntry {
    fx.harness
        .reports
        .post_status(fx.domain_project, fx.worker, text.into())
        .await
        .expect("post_status")
}

async fn submit_failed(fx: &FeedFixture, summary: &str) -> kas_domain::Report {
    fx.harness
        .reports
        .submit(NewReport {
            project: fx.domain_project,
            agent: fx.worker,
            task: None,
            outcome: ReportOutcome::Failed,
            summary: summary.into(),
            files_changed: Vec::new(),
            learnings: Vec::new(),
            blockers: None,
        })
        .await
        .expect("submit")
}

async fn list_feed(
    ws: &mut kas_server::testing::WsStream,
    project: kas_protocol::ProjectId,
    before: Option<kas_protocol::FeedEntryId>,
    limit: Option<u32>,
    request_id: RequestId,
) -> Vec<kas_protocol::FeedEntryDto> {
    send_request(
        ws,
        request_id,
        Command::ListFeed {
            project,
            before,
            limit,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Feed { entries },
    } = expect_success(ws, request_id).await
    else {
        panic!("expected Feed");
    };
    entries
}

async fn list_reports(
    ws: &mut kas_server::testing::WsStream,
    project: kas_protocol::ProjectId,
    task: Option<kas_protocol::TaskId>,
    limit: Option<u32>,
    request_id: RequestId,
) -> Vec<kas_protocol::ReportDto> {
    send_request(
        ws,
        request_id,
        Command::ListReports {
            project,
            task,
            limit,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Reports { reports },
    } = expect_success(ws, request_id).await
    else {
        panic!("expected Reports");
    };
    reports
}

async fn expect_not_found(ws: &mut kas_server::testing::WsStream, request_id: RequestId) {
    loop {
        match recv_server(ws).await {
            ServerMessage::Event { .. } => {}
            ServerMessage::Response {
                id,
                outcome: Outcome::Failure { error },
            } if error.code == ErrorCode::NotFound => {
                assert_eq!(id, request_id);
                return;
            }
            other => panic!("expected not found, got {other:?}"),
        }
    }
}

#[tokio::test]
async fn list_feed_pages_newest_first_with_before_and_limit() {
    let mut fx = spawn_project().await;
    let first = post_status(&fx, "one").await;
    let second = post_status(&fx, "two").await;
    let third = post_status(&fx, "three").await;

    let page = list_feed(&mut fx.ws, fx.project.clone(), None, Some(2), RequestId(40)).await;
    assert_eq!(page.len(), 2);
    assert_eq!(page[0].text, "three");
    assert_eq!(page[1].text, "two");
    assert!(matches!(page[0].kind, FeedKind::Status));

    let older = list_feed(
        &mut fx.ws,
        fx.project.clone(),
        Some(kas_protocol::FeedEntryId::new(page[1].id.as_str())),
        Some(2),
        RequestId(41),
    )
    .await;
    assert_eq!(older.len(), 1);
    assert_eq!(older[0].text, "one");
    assert_eq!(older[0].id.as_str(), first.id().to_string());
    let _ = (second, third);
}

#[tokio::test]
async fn list_reports_orders_by_project_and_task() {
    let mut fx = spawn_project().await;
    let tasks = TaskService::new(fx.harness.deps.clone());
    let task = tasks
        .create(
            fx.domain_project,
            TaskTitle::new("Feed listing").expect("title"),
            kas_domain::TaskSpec::default(),
            RoleName::new("edit").expect("role"),
        )
        .await
        .expect("create");
    let older = fx
        .harness
        .reports
        .submit(NewReport {
            project: fx.domain_project,
            agent: fx.worker,
            task: Some(task.id()),
            outcome: ReportOutcome::Completed,
            summary: "first pass".into(),
            files_changed: Vec::new(),
            learnings: Vec::new(),
            blockers: None,
        })
        .await
        .expect("older");
    let newer = fx
        .harness
        .reports
        .submit(NewReport {
            project: fx.domain_project,
            agent: fx.worker,
            task: Some(task.id()),
            outcome: ReportOutcome::Blocked,
            summary: "need help".into(),
            files_changed: Vec::new(),
            learnings: Vec::new(),
            blockers: Some("waiting on api".into()),
        })
        .await
        .expect("newer");

    let by_project =
        list_reports(&mut fx.ws, fx.project.clone(), None, Some(1), RequestId(42)).await;
    assert_eq!(by_project.len(), 1);
    assert_eq!(by_project[0].id.as_str(), newer.id().to_string());

    let by_task = list_reports(
        &mut fx.ws,
        fx.project.clone(),
        Some(kas_protocol::TaskId::new(task.id().to_string())),
        None,
        RequestId(43),
    )
    .await;
    assert_eq!(by_task.len(), 2);
    assert_eq!(by_task[0].id.as_str(), older.id().to_string());
    assert_eq!(by_task[1].id.as_str(), newer.id().to_string());
}

#[tokio::test]
async fn list_feed_and_reports_unknown_project_are_not_found() {
    let (mut ws, _harness) = connect_welcomed("secret").await;
    send_request(
        &mut ws,
        RequestId(44),
        Command::ListFeed {
            project: kas_protocol::ProjectId::new(UNKNOWN_PROJECT),
            before: None,
            limit: None,
        },
    )
    .await;
    expect_not_found(&mut ws, RequestId(44)).await;
    send_request(
        &mut ws,
        RequestId(45),
        Command::ListReports {
            project: kas_protocol::ProjectId::new(UNKNOWN_PROJECT),
            task: None,
            limit: None,
        },
    )
    .await;
    expect_not_found(&mut ws, RequestId(45)).await;
}

#[tokio::test]
async fn report_and_feed_events_reach_the_ws_client() {
    let mut fx = spawn_project().await;
    while recv_server_timeout(&mut fx.ws, Duration::from_millis(50))
        .await
        .is_some()
    {}
    let report = submit_failed(&fx, "provider error").await;
    let report_id = report.id().to_string();
    let mut saw_report = false;
    let mut saw_feed = false;
    drain_events(&mut fx.ws, |event| {
        match event {
            Event::ReportCreated { report: dto } => {
                assert_eq!(dto.id.as_str(), report_id);
                saw_report = true;
            }
            Event::FeedAppended { entry } if matches!(entry.kind, FeedKind::Report { .. }) => {
                saw_feed = true;
            }
            _ => {}
        }
        saw_report && saw_feed
    })
    .await;

    post_status(&fx, "status line").await;
    drain_events(&mut fx.ws, |event| {
        matches!(
            event,
            Event::FeedAppended { entry }
                if entry.text == "status line" && matches!(entry.kind, FeedKind::Status)
        )
    })
    .await;
}

async fn drain_events(
    ws: &mut kas_server::testing::WsStream,
    mut complete: impl FnMut(&Event) -> bool,
) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while tokio::time::Instant::now() < deadline {
        let Some(frame) = recv_server_timeout(ws, Duration::from_millis(200)).await else {
            continue;
        };
        match frame {
            ServerMessage::Event { event } => {
                if complete(&event) {
                    return;
                }
            }
            other => panic!("unexpected frame {other:?}"),
        }
    }
    panic!("missing feed or report event");
}
