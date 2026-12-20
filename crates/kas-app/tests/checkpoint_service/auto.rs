use super::*;
use std::sync::Arc;

#[tokio::test]
async fn auto_checkpoint_labels_on_workflow() {
    let fx = fixture().await;
    let task = task_in_review(&fx).await;
    fx.tasks
        .apply(
            kas_app::ProjectScope::Owner,
            task.id(),
            TaskCommand::RequestChanges,
        )
        .await
        .unwrap();
    assert_eq!(
        create_labels(&fx.workspace),
        [
            "Before work started",
            "Submitted for review",
            "Sent back for changes"
        ]
    );
}

#[tokio::test]
async fn complete_from_todo_only_submitted_label() {
    let fx = fixture().await;
    let worker = seed_worker(&fx, "solo", true).await;
    let task = fx
        .tasks
        .assign(
            kas_app::ProjectScope::Owner,
            new_task(&fx, "Quick").await.id(),
            Some(worker.id()),
        )
        .await
        .unwrap();
    fx.tasks
        .complete(
            kas_app::ProjectScope::Owner,
            task.id(),
            "done in one shot".into(),
        )
        .await
        .unwrap();
    assert_eq!(create_labels(&fx.workspace), ["Submitted for review"]);
}

#[tokio::test]
async fn send_back_takes_sent_back_checkpoint() {
    let fx = fixture().await;
    let task = task_in_review(&fx).await;
    let prior = create_labels(&fx.workspace).len();
    ReviewService::new(fx.deps.clone(), Arc::clone(&fx.mailbox))
        .send_back(task.id(), "please fix".into())
        .await
        .unwrap();
    let added: Vec<_> = create_labels(&fx.workspace)
        .into_iter()
        .skip(prior)
        .collect();
    assert_eq!(added, ["Sent back for changes"]);
}

#[tokio::test]
async fn failing_auto_checkpoint_does_not_fail_status() {
    let fx = fixture().await;
    let worker = seed_worker(&fx, "worker", true).await;
    fx.workspace
        .push_checkpoint(Err(AppError::Runtime("boom".into())));
    let task = assign_start(&fx, new_task(&fx, "T").await, worker.id()).await;
    assert_eq!(*task.status(), TaskStatus::InProgress);
}
