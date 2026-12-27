//! Which of several assigned tasks a completion report is filed on.

use super::{Fx, args, fixture};
use kas_app::testing::{assign_and_start, create_titled_task, save_named_agent};
use kas_app::{AppError, CompleteArgs, ProjectScope};
use kas_domain::{AgentId, AgentKind, TaskCommand, TaskId, TaskStatus};

async fn todo(fx: &Fx, title: &str, agent: AgentId) -> TaskId {
    let task = create_titled_task(&fx.tasks, fx.project, title).await;
    fx.tasks
        .assign(ProjectScope::Owner, task.id(), Some(agent))
        .await
        .expect("assign");
    task.id()
}

async fn status(fx: &Fx, id: TaskId) -> TaskStatus {
    let task = fx.tasks.get(ProjectScope::Owner, id).await.expect("task");
    task.status().clone()
}

/// Completes and returns the task the report went to.
async fn complete(fx: &Fx, task: Option<TaskId>) -> Option<TaskId> {
    let args = CompleteArgs {
        task,
        ..args("done", None)
    };
    let done = fx
        .service
        .complete_task(fx.worker, args)
        .await
        .expect("complete");
    done.filed().map(|(task, report)| {
        assert_eq!(report.task(), Some(task.id()));
        task.id()
    })
}

#[tokio::test]
async fn a_done_task_is_passed_over_for_the_todo_one() {
    let fx = fixture(true).await;
    let done = todo(&fx, "first", fx.worker).await;
    assert_eq!(complete(&fx, None).await, Some(done));
    fx.tasks
        .apply(ProjectScope::Owner, done, TaskCommand::Approve)
        .await
        .expect("approve");
    let next = todo(&fx, "second", fx.worker).await;
    assert_eq!(complete(&fx, None).await, Some(next));
    assert_eq!(status(&fx, next).await, TaskStatus::Review);
}

async fn refusal(fx: &Fx) -> String {
    fx.service
        .complete_task(fx.worker, args("done", None))
        .await
        .expect_err("ambiguous")
        .to_string()
}

#[tokio::test]
async fn two_todo_tasks_need_a_name() {
    let fx = fixture(true).await;
    let older = todo(&fx, "older", fx.worker).await;
    let newer = todo(&fx, "newer", fx.worker).await;
    let message = refusal(&fx).await;
    assert!(message.contains(&older.to_string()), "{message}");
    assert!(message.contains(&newer.to_string()), "{message}");
    assert_eq!(complete(&fx, Some(older)).await, Some(older));
    // The one still open wins over the one in review.
    assert_eq!(complete(&fx, None).await, Some(newer));
}

#[tokio::test]
async fn a_named_task_is_completed_and_a_foreign_one_refused() {
    let fx = fixture(true).await;
    let older = todo(&fx, "older", fx.worker).await;
    todo(&fx, "newer", fx.worker).await;
    assert_eq!(complete(&fx, Some(older)).await, Some(older));

    let other = save_named_agent(&fx.deps, fx.project, "other", AgentKind::Worker).await;
    let theirs = todo(&fx, "theirs", other).await;
    let refused = fx
        .service
        .complete_task(
            fx.worker,
            CompleteArgs {
                task: Some(theirs),
                ..args("done", None)
            },
        )
        .await
        .expect_err("foreign");
    assert!(matches!(refused, AppError::NotFound { .. }), "{refused}");
    assert_eq!(status(&fx, theirs).await, TaskStatus::Todo);
}

#[tokio::test]
async fn two_tasks_in_progress_need_a_name() {
    let fx = fixture(true).await;
    let mut started = Vec::new();
    for title in ["one", "two"] {
        let task = create_titled_task(&fx.tasks, fx.project, title).await;
        started.push(assign_and_start(&fx.tasks, task, fx.worker).await.id());
    }
    let message = refusal(&fx).await;
    assert!(
        started.iter().all(|id| message.contains(&id.to_string())),
        "{message}"
    );
    assert_eq!(complete(&fx, Some(started[0])).await, Some(started[0]));
}

#[tokio::test]
async fn without_an_open_task_the_report_still_reaches_the_coordinator() {
    let fx = fixture(true).await;
    assert_eq!(complete(&fx, None).await, None);
    let inbox = fx
        .mailbox
        .inbox(fx.coordinator.expect("coord"), false)
        .await
        .expect("inbox");
    assert_eq!(inbox.len(), 1);
    assert!(inbox[0].body().contains("done"));
}
