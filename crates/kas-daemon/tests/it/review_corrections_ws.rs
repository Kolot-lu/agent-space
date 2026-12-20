//! Composed daemon send-backs propose a rule when the same review comment repeats.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::TaskService;
use kas_domain::{AgentId, ProjectId, RoleName, TaskSpec, TaskTitle};
use kas_protocol::{
    AgentKind, Command, CommandOutput, RecordStatus, RequestId, RuleSource, RuleView,
    ServerMessage, TaskId as WireTaskId,
};
use kas_server::testing::{connect, expect_agent_response, send_request};
use std::collections::VecDeque;
use std::str::FromStr;
use std::time::Duration;

const COMMENT: &str = "Always add a regression test for the failing path.";

#[tokio::test]
async fn repeated_send_backs_propose_a_correction_rule() {
    let token = "review-corrections-token";
    let (deps, addr, _data) = crate::common::compose_serve_with_deps(token).await;
    let mut ws = connect(&format!("ws://{addr}/ui")).await;
    crate::common::hello_and_welcome(&mut ws, token).await;
    let (project, worker, _git) = spawn_worker(&mut ws).await;
    let tasks = TaskService::new(deps);
    let mut next_id = 10u32;
    let mut backlog = VecDeque::new();

    let first = review_task(&tasks, project, worker, "Say hello").await;
    send_back(&mut ws, &mut backlog, &mut next_id, first).await;
    let second = review_task(&tasks, project, worker, "Other work").await;
    send_back(&mut ws, &mut backlog, &mut next_id, second).await;

    let rules = list_proposed(&mut ws, &mut backlog, &mut next_id, project).await;
    assert_eq!(
        rules.len(),
        1,
        "expected one proposed correction rule: {rules:?}"
    );
    assert_eq!(rules[0].source, RuleSource::Correction);
    assert_eq!(rules[0].status, RecordStatus::Proposed);
    assert!(
        rules[0].body.contains("\"Other work\"") && rules[0].body.contains("\"Say hello\""),
        "{}",
        rules[0].body
    );
}

async fn spawn_worker(
    ws: &mut kas_server::testing::WsStream,
) -> (ProjectId, AgentId, tempfile::TempDir) {
    let (git, project) = crate::common::create_project(ws, "ReviewRules").await;
    send_request(
        ws,
        RequestId(2),
        Command::SpawnAgent {
            project: project.clone(),
            agent: crate::common::relay_agent("worker", AgentKind::Worker),
        },
    )
    .await;
    let agent = tokio::time::timeout(
        Duration::from_secs(30),
        expect_agent_response(ws, RequestId(2)),
    )
    .await
    .expect("SpawnAgent timed out");
    (
        ProjectId::from_str(project.as_str()).expect("project id"),
        AgentId::from_str(agent.id.as_str()).expect("agent id"),
        git,
    )
}

async fn review_task(
    tasks: &TaskService,
    project: ProjectId,
    worker: AgentId,
    title: &str,
) -> WireTaskId {
    let created = tasks
        .create(
            project,
            TaskTitle::new(title).expect("task title"),
            TaskSpec {
                description: format!("prepare {title} for review"),
                ..TaskSpec::default()
            },
            RoleName::new("core").expect("task role"),
        )
        .await
        .expect("task created");
    tasks
        .assign(kas_app::ProjectScope::Owner, created.id(), Some(worker))
        .await
        .expect("assign");
    let submitted = tasks
        .complete(
            kas_app::ProjectScope::Owner,
            created.id(),
            "ready for review".into(),
        )
        .await
        .expect("complete");
    WireTaskId::new(submitted.id().to_string())
}

async fn send_back(
    ws: &mut kas_server::testing::WsStream,
    backlog: &mut VecDeque<ServerMessage>,
    next_id: &mut u32,
    task: WireTaskId,
) {
    match crate::common::request_output(
        ws,
        take_id(next_id),
        Command::SendBackTask {
            task: task.clone(),
            comment: COMMENT.to_owned(),
        },
        backlog,
    )
    .await
    {
        CommandOutput::Task { task: updated } => {
            assert_eq!(updated.id, task);
        }
        other => panic!("expected Task, got {other:?}"),
    }
}

async fn list_proposed(
    ws: &mut kas_server::testing::WsStream,
    backlog: &mut VecDeque<ServerMessage>,
    next_id: &mut u32,
    project: ProjectId,
) -> Vec<RuleView> {
    match crate::common::request_output(
        ws,
        take_id(next_id),
        Command::ListRules {
            project_id: kas_protocol::ProjectId::new(project.to_string()),
            statuses: vec![RecordStatus::Proposed],
            tag: None,
            scope: None,
        },
        backlog,
    )
    .await
    {
        CommandOutput::Rules { rules } => rules,
        other => panic!("expected Rules, got {other:?}"),
    }
}

fn take_id(next_id: &mut u32) -> RequestId {
    let id = RequestId(*next_id);
    *next_id += 1;
    id
}
