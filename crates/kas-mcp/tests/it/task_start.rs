//! A todo task starts when its assignee opens it or runs a command on it, and not otherwise.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::commands::long_script;
use crate::common::fixture::{Fixture, fixture};
use crate::common::http::{call_coord_tool, call_worker_tool};
use crate::common::seed::seed_task;
use kas_domain::{TaskCommand, TaskId, TaskStatus};

const RUN_ECHO: &str = r#"{"argv":["echo","hi"],"class":"other","wait":"detached"}"#;

async fn status(fx: &Fixture, id: TaskId) -> TaskStatus {
    let task = fx
        .app
        .deps()
        .tasks
        .get(id)
        .await
        .expect("get")
        .expect("row");
    task.status().clone()
}

async fn start(fx: &Fixture, id: TaskId) {
    fx.app
        .tasks()
        .apply(kas_app::ProjectScope::Owner, id, TaskCommand::Start)
        .await
        .expect("start");
}

#[tokio::test]
async fn get_my_task_starts_the_only_todo_task() {
    let fx = fixture("kas-mcp-start-open").await;
    let task = seed_task(&fx, "Only", Some(fx.worker_id)).await;

    let text = call_worker_tool(&fx, "get_my_task", "{}").await;

    assert_eq!(status(&fx, task).await, TaskStatus::InProgress);
    assert!(text.contains("Only"), "{text}");
    assert!(
        text.contains("in_progress"),
        "the answer shows it started: {text}"
    );
}

#[tokio::test]
async fn get_my_task_picks_none_of_two_todo_tasks() {
    let fx = fixture("kas-mcp-start-two").await;
    let older = seed_task(&fx, "Older", Some(fx.worker_id)).await;
    let newer = seed_task(&fx, "Newer", Some(fx.worker_id)).await;

    call_worker_tool(&fx, "get_my_task", "{}").await;

    assert_eq!(status(&fx, older).await, TaskStatus::Todo);
    assert_eq!(status(&fx, newer).await, TaskStatus::Todo);
}

#[tokio::test]
async fn no_move_for_a_todo_task_while_another_is_in_progress() {
    let fx = fixture("kas-mcp-start-other").await;
    let busy = seed_task(&fx, "Busy", Some(fx.worker_id)).await;
    start(&fx, busy).await;
    let later = seed_task(&fx, "Later", Some(fx.worker_id)).await;

    call_worker_tool(&fx, "get_my_task", "{}").await;
    fx.command_runner.push_script(long_script());
    call_worker_tool(&fx, "run_command", RUN_ECHO).await;

    assert_eq!(status(&fx, later).await, TaskStatus::Todo);
    assert_eq!(status(&fx, busy).await, TaskStatus::InProgress);
}

#[tokio::test]
async fn run_command_starts_the_todo_task_the_agent_is_on() {
    let fx = fixture("kas-mcp-start-run").await;
    let task = seed_task(&fx, "Build it", Some(fx.worker_id)).await;
    fx.command_runner.push_script(long_script());

    let run = call_worker_tool(&fx, "run_command", RUN_ECHO).await;

    assert!(run.contains("id="), "{run}");
    assert_eq!(status(&fx, task).await, TaskStatus::InProgress);
}

#[tokio::test]
async fn reading_tasks_as_the_coordinator_moves_nothing() {
    let fx = fixture("kas-mcp-start-read").await;
    let task = seed_task(&fx, "Read only", Some(fx.worker_id)).await;

    call_coord_tool(&fx, "list_tasks", "{}").await;
    call_coord_tool(&fx, "get_task", &format!(r#"{{"task":"{task}"}}"#)).await;

    assert_eq!(status(&fx, task).await, TaskStatus::Todo);
}

#[tokio::test]
async fn a_started_task_is_not_started_again() {
    let fx = fixture("kas-mcp-start-once").await;
    let task = seed_task(&fx, "Once", Some(fx.worker_id)).await;

    call_worker_tool(&fx, "get_my_task", "{}").await;
    let saved_before = fx.app.deps().tasks.get(task).await.unwrap().unwrap();
    call_worker_tool(&fx, "get_my_task", "{}").await;
    call_worker_tool(&fx, "get_my_task", "{}").await;

    let saved_after = fx.app.deps().tasks.get(task).await.unwrap().unwrap();
    assert_eq!(format!("{saved_before:?}"), format!("{saved_after:?}"));
}
