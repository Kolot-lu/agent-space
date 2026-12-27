//! Cancelling a task: nothing of it is merged or handed in, and it can be brought back.

#![allow(clippy::panic)]

use super::*;
use kas_domain::Task;

async fn cancel(fx: &Fixture, task: &Task) -> AppResult<kas_app::CancelledTask> {
    fx.review
        .cancel_task(
            ProjectScope::Owner,
            task.id(),
            Some("not needed".into()),
            Sender::User,
        )
        .await
}

fn refused_as_cancelled<T: std::fmt::Debug>(result: AppResult<T>) {
    match result {
        Err(AppError::Validation(message)) => {
            assert!(message.contains("was cancelled (not needed)"), "{message}");
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn a_cancelled_task_is_neither_approved_nor_handed_in_again() {
    let fx = fixture().await;
    let _ = seed_coord(&fx).await;
    let worker = seed_worktree_worker(&fx).await;
    let task = task_in_review(&fx, Some(worker.id())).await;

    let cancelled = cancel(&fx, &task).await.expect("cancel");

    assert_eq!(*cancelled.task.status(), TaskStatus::Cancelled);
    assert_eq!(cancelled.task.hand_ins(), []);
    let notes = fx.deps.messages.inbox(worker.id(), false).await;
    let [note] = &notes.expect("inbox")[..] else {
        panic!("one note");
    };
    assert!(note.body().contains("Reason: not needed"));
    refused_as_cancelled(fx.review.approve(ProjectScope::Owner, task.id()).await);
    refused_as_cancelled(
        fx.tasks
            .complete(ProjectScope::Owner, task.id(), "done".into())
            .await,
    );
    refused_as_cancelled(
        fx.tasks
            .apply(ProjectScope::Owner, task.id(), TaskCommand::SubmitForReview)
            .await,
    );
}

#[tokio::test]
async fn dependents_are_named_and_a_reopened_task_is_unassigned() {
    let fx = fixture().await;
    let worker = seed_worktree_worker(&fx).await;
    let task = task_in_review(&fx, Some(worker.id())).await;
    let mut next = kas_app::testing::create_titled_task(&fx.tasks, fx.project, "Next").await;
    next.set_dependencies(vec![task.id()]).expect("depends");
    fx.deps.tasks.save(&next).await.expect("save");

    let cancelled = cancel(&fx, &task).await.expect("cancel");
    let again = cancel(&fx, &task).await;
    let reopened = fx
        .review
        .reopen_task(ProjectScope::Owner, task.id())
        .await
        .expect("reopen");

    assert_eq!(cancelled.dependents, [next]);
    assert!(matches!(again, Err(AppError::Validation(_))), "{again:?}");
    assert_eq!(*reopened.status(), TaskStatus::Todo);
    assert_eq!(reopened.assignee(), None);
    assert_eq!(reopened.cancellation(), None);
}

#[tokio::test]
async fn a_done_task_cannot_be_cancelled() {
    let fx = fixture().await;
    let task = task_in_review(&fx, None).await;
    assert_approve_done(&fx.review, &fx, task.id(), None).await;

    let refused = cancel(&fx, &task).await;

    assert!(
        matches!(refused, Err(AppError::Validation(_))),
        "{refused:?}"
    );
}
