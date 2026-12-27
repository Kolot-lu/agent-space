//! A worker's notes and task context follow the task it is working on.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::fixture::{Fixture, fixture};
use crate::common::http::{call_coord_tool, call_worker_tool};
use crate::common::seed::seed_task;
use kas_domain::{TaskId, TaskStatus};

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

#[tokio::test]
async fn a_note_starts_the_only_todo_task_and_names_it() {
    let fx = fixture("kas-mcp-current-start").await;
    let task = seed_task(&fx, "Only", Some(fx.worker_id)).await;

    call_worker_tool(&fx, "report_progress", r#"{"note":"first"}"#).await;

    assert_eq!(status(&fx, task).await, TaskStatus::InProgress);
    let mail = call_coord_tool(&fx, "read_inbox", "{}").await;
    assert!(
        mail.contains(&format!("Task {task} \"Only\": first")),
        "{mail}"
    );
    let context = call_worker_tool(&fx, "get_task_context", "{}").await;
    assert!(context.contains("Only"), "{context}");
}

#[tokio::test]
async fn a_note_picks_no_task_by_itself_when_two_wait_and_refuses_others() {
    let fx = fixture("kas-mcp-current-task").await;
    let older = seed_task(&fx, "Older", Some(fx.worker_id)).await;
    let newer = seed_task(&fx, "Newer", Some(fx.worker_id)).await;
    let foreign = seed_task(&fx, "Unassigned", None).await;

    let reply = call_worker_tool(&fx, "report_progress", r#"{"note":"first"}"#).await;
    assert!(reply.contains("pass `task`"), "{reply}");
    assert_eq!(status(&fx, newer).await, TaskStatus::Todo);
    let args = format!(r#"{{"note":"second","task":"{older}"}}"#);
    call_worker_tool(&fx, "report_progress", &args).await;
    assert_eq!(status(&fx, older).await, TaskStatus::InProgress);
    let args = format!(r#"{{"note":"third","task":"{foreign}"}}"#);
    let refused = call_worker_tool(&fx, "report_progress", &args).await;
    assert!(refused.to_lowercase().contains("not found"), "{refused}");

    let mail = call_coord_tool(&fx, "read_inbox", "{}").await;
    assert!(mail.contains("first"), "{mail}");
    assert!(
        mail.contains(&format!("Task {older} \"Older\": second")),
        "{mail}"
    );
    assert!(!mail.contains("third"), "{mail}");
}
