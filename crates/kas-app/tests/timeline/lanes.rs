//! Window, lane assembly and empty-task cases.

use super::support::{
    Fixture, apply_owner, assign_owner, checkpoint, fixture, new_task, seed_worker, wait_finished,
};
use kas_app::testing::FakeProcessScript;
use kas_app::{CheckpointList, Clock, ProjectScope, RunCommandRequest, TaskTimeline, TimelineLane};
use kas_domain::{
    AgentEventKind, AgentId, CommandClass, MessageKind, Recipient, Sender, Task, TaskCommand,
    ToolCallStatus, ToolKind, WaitMode,
};
use std::time::Duration;

#[tokio::test]
async fn never_started_task_has_empty_timeline() {
    let fx = fixture().await;
    let task = new_task(&fx, "Idle").await;
    let timeline = fx
        .timeline
        .task_timeline(ProjectScope::Owner, task.id())
        .await
        .unwrap();
    assert_eq!(timeline.entries, []);
    assert_eq!(timeline.from, None);
    assert_eq!(timeline.to, None);
    assert!(!timeline.truncated);
}

#[tokio::test]
async fn started_task_collects_lanes_in_time_order() {
    let fx = fixture().await;
    let worker = seed_worker(&fx, fx.project, "worker").await;
    let started = start_assigned(&fx, "Ship it", worker.id()).await;
    append_turn(&fx, worker.id()).await;
    run_echo(&fx, worker.id()).await;
    send_note_and_checkpoints(&fx, worker.id()).await;
    fx.tasks
        .apply(
            ProjectScope::Owner,
            started.id(),
            TaskCommand::SubmitForReview,
        )
        .await
        .unwrap();
    fx.clock.advance(Duration::from_secs(1));
    fx.review
        .send_back(ProjectScope::Owner, started.id(), "fix tests".into())
        .await
        .unwrap();

    let timeline = fx
        .timeline
        .task_timeline(ProjectScope::Owner, started.id())
        .await
        .unwrap();
    assert_started_lanes(&timeline);
}

#[tokio::test]
async fn events_outside_the_window_are_excluded() {
    let fx = fixture().await;
    let worker = seed_worker(&fx, fx.project, "worker").await;
    let task = new_task(&fx, "Window").await;
    assign_owner(&fx, task.id(), worker.id()).await;
    append_prompt(
        &fx,
        worker.id(),
        fx.clock.now() - time::Duration::hours(1),
        "too early",
    )
    .await;
    let started = apply_owner(&fx, task.id(), TaskCommand::Start).await;
    fx.clock.advance(Duration::from_secs(1));
    append_prompt(&fx, worker.id(), fx.clock.now(), "inside").await;
    apply_owner(&fx, started.id(), TaskCommand::SubmitForReview).await;
    apply_owner(&fx, started.id(), TaskCommand::Approve).await;
    fx.clock.advance(Duration::from_secs(5));
    append_prompt(&fx, worker.id(), fx.clock.now(), "too late").await;

    let timeline = fx
        .timeline
        .task_timeline(ProjectScope::Owner, started.id())
        .await
        .unwrap();
    let titles: Vec<_> = timeline
        .entries
        .iter()
        .filter(|entry| entry.lane == TimelineLane::Turn)
        .map(|entry| entry.title.as_str())
        .collect();
    assert_eq!(titles, vec!["inside"]);
}

async fn start_assigned(fx: &Fixture, title: &str, worker: AgentId) -> Task {
    let task = new_task(fx, title).await;
    assign_owner(fx, task.id(), worker).await;
    apply_owner(fx, task.id(), TaskCommand::Start).await
}

async fn append_turn(fx: &Fixture, worker: AgentId) {
    fx.clock.advance(Duration::from_secs(1));
    append_prompt(fx, worker, fx.clock.now(), "Please implement the parser").await;
    fx.clock.advance(Duration::from_secs(1));
    append_event(
        fx,
        worker,
        AgentEventKind::ToolCall {
            call_id: "c1".into(),
            title: "Read file".into(),
            tool_kind: ToolKind::Read,
            description: None,
            added: None,
            removed: None,
        },
    )
    .await;
    fx.clock.advance(Duration::from_secs(2));
    append_event(
        fx,
        worker,
        AgentEventKind::ToolResult {
            call_id: "c1".into(),
            status: ToolCallStatus::Completed,
            output: None,
        },
    )
    .await;
    fx.clock.advance(Duration::from_secs(1));
    append_event(
        fx,
        worker,
        AgentEventKind::TurnFinished {
            stop_reason: kas_domain::StopReason::EndTurn,
        },
    )
    .await;
}

async fn append_prompt(fx: &Fixture, worker: AgentId, at: time::OffsetDateTime, text: &str) {
    fx.deps
        .event_log
        .append(
            worker,
            at,
            AgentEventKind::UserMessage {
                text: text.into(),
                attachments: Vec::new(),
            },
        )
        .await
        .unwrap();
}

async fn append_event(fx: &Fixture, worker: AgentId, kind: AgentEventKind) {
    fx.deps
        .event_log
        .append(worker, fx.clock.now(), kind)
        .await
        .unwrap();
}

async fn run_echo(fx: &Fixture, worker: AgentId) {
    fx.runner.push_script(FakeProcessScript {
        lines: vec!["ok".into()],
        exit_code: 0,
        delay: None,
        rss_bytes: Some(512),
        pid: Some(1),
    });
    let run = fx
        .commands
        .run(RunCommandRequest {
            project: fx.project,
            agent: Some(worker),
            argv: vec!["echo".into(), "hi".into()],
            cwd: Some(fx.root.path().to_path_buf()),
            class: Some(CommandClass::Other),
            wait: WaitMode::Detached,
            env: Vec::new(),
            secrets: kas_app::ResolvedSecrets::empty(),
            task: None,
            description: None,
        })
        .await
        .unwrap();
    wait_finished(fx, run.id()).await;
}

async fn send_note_and_checkpoints(fx: &Fixture, worker: AgentId) {
    fx.clock.advance(Duration::from_secs(1));
    fx.mailbox
        .send(
            ProjectScope::Owner,
            fx.project,
            Sender::User,
            Recipient::Agent { id: worker },
            MessageKind::Note,
            "hello".into(),
            "please continue".into(),
            None,
        )
        .await
        .unwrap();
    let t1 = fx.clock.now().unix_timestamp();
    fx.clock.advance(Duration::from_secs(1));
    let t2 = fx.clock.now().unix_timestamp();
    fx.workspace.push_checkpoint_list(Ok(CheckpointList {
        items: vec![checkpoint(2, "second", t2), checkpoint(1, "first", t1)],
        current: Some(2),
    }));
}

fn assert_started_lanes(timeline: &TaskTimeline) {
    let lanes: Vec<_> = timeline.entries.iter().map(|entry| entry.lane).collect();
    assert!(lanes.contains(&TimelineLane::Turn));
    assert!(lanes.contains(&TimelineLane::ToolCall));
    assert!(lanes.contains(&TimelineLane::Command));
    assert!(lanes.contains(&TimelineLane::Message));
    assert_eq!(
        lanes
            .iter()
            .filter(|lane| **lane == TimelineLane::Checkpoint)
            .count(),
        2
    );
    assert!(lanes.contains(&TimelineLane::Review));

    let turn = timeline
        .entries
        .iter()
        .find(|entry| entry.lane == TimelineLane::Turn)
        .unwrap();
    assert!(turn.until.is_some());
    assert_eq!(turn.title, "Please implement the parser");
    let tool = timeline
        .entries
        .iter()
        .find(|entry| entry.lane == TimelineLane::ToolCall)
        .unwrap();
    assert!(tool.until.is_some());
    let command = timeline
        .entries
        .iter()
        .find(|entry| entry.lane == TimelineLane::Command)
        .unwrap();
    assert!(command.until.is_some());
    assert_eq!(command.title, "echo hi");

    let times: Vec<_> = timeline.entries.iter().map(|entry| entry.at).collect();
    let mut sorted = times.clone();
    sorted.sort();
    assert_eq!(times, sorted);
}
