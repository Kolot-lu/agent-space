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

#[tokio::test]
async fn the_coordinator_closes_a_task_without_a_merge() {
    let fx = fixture("kas-mcp-close").await;
    let task = seed_task(&fx, "Already there", None).await;
    let command = |name: &str, close: bool| {
        format!(r#"{{"task":"{task}","command":"{name}","close_without_merge":{close}}}"#)
    };
    call_coord_tool(&fx, "update_task", &command("start", false)).await;

    let refused = call_coord_tool(&fx, "update_task", &command("start", true)).await;
    assert!(refused.contains("with approve only"), "{refused}");
    call_coord_tool(&fx, "update_task", &command("submit_for_review", false)).await;
    let closed = call_coord_tool(&fx, "update_task", &command("approve", true)).await;

    assert_eq!(closed, "approved");
    assert_eq!(status(&fx, task).await, TaskStatus::Done);
}

#[tokio::test]
async fn the_coordinator_edits_a_task_and_is_warned_about_work_in_review() {
    let fx = fixture("kas-mcp-edit-task").await;
    let task = seed_task(&fx, "Draft", None).await;
    let step = |name: &str| format!(r#"{{"task":"{task}","command":"{name}"}}"#);
    let retitle = format!(r#"{{"task":"{task}","title":"Final"}}"#);

    let edited = call_coord_tool(&fx, "edit_task", &retitle).await;
    assert!(edited.starts_with("edited"), "{edited}");
    assert!(edited.contains("Final"), "{edited}");
    assert!(!edited.contains("old text"), "{edited}");
    let again = call_coord_tool(&fx, "edit_task", &retitle).await;
    assert!(again.starts_with("unchanged"), "{again}");

    call_coord_tool(&fx, "update_task", &step("start")).await;
    call_coord_tool(&fx, "update_task", &step("submit_for_review")).await;
    let late = format!(r#"{{"task":"{task}","description":"More."}}"#);
    let warned = call_coord_tool(&fx, "edit_task", &late).await;
    assert!(warned.contains("made for the old text"), "{warned}");
    let id = format!(r#"{{"task":"{task}"}}"#);
    let review = call_coord_tool(&fx, "get_task_review", &id).await;
    assert!(review.contains("changed after the hand-in"), "{review}");
}

#[tokio::test]
async fn a_cancelled_task_is_not_completed_by_its_worker() {
    let fx = fixture("kas-mcp-cancel-task").await;
    let task = seed_task(&fx, "Unwanted", Some(fx.worker_id)).await;
    let cancel = format!(r#"{{"task":"{task}","command":"cancel","comment":"changed our mind"}}"#);

    let cancelled = call_coord_tool(&fx, "update_task", &cancel).await;
    assert!(cancelled.starts_with("cancelled"), "{cancelled}");
    let mine = call_worker_tool(&fx, "get_my_task", "{}").await;
    assert!(mine.contains("Reason: changed our mind"), "{mine}");
    let done = call_worker_tool(&fx, "complete_task", r#"{"summary":"done"}"#).await;
    assert!(done.contains("was cancelled"), "{done}");
    assert_eq!(status(&fx, task).await, TaskStatus::Cancelled);
}
