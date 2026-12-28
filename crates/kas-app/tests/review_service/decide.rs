//! Decisions of a task: who hears of them and what they mean for work in review.

#![allow(clippy::panic)]

use super::*;

#[tokio::test]
async fn a_decision_reaches_the_assignee_and_marks_work_in_review() {
    let fx = fixture().await;
    let coordinator = seed_coord(&fx).await;
    let worker = seed_worktree_worker(&fx).await;
    let task = task_in_review(&fx, Some(worker.id())).await;
    let by = Sender::Agent {
        id: coordinator.id(),
    };

    let decided = fx
        .review
        .add_decision(ProjectScope::Owner, task.id(), "Keep the old URL.", by)
        .await
        .expect("add");

    assert!(decided.text_changed_after_hand_in());
    let inbox = fx.deps.messages.inbox(worker.id(), false).await;
    let [note] = &inbox.expect("inbox")[..] else {
        panic!("one note");
    };
    assert!(note.body().contains("Ship feature"), "{}", note.body());
    assert!(
        note.body().ends_with("Keep the old URL."),
        "{}",
        note.body()
    );

    let removed = fx
        .review
        .remove_decision(ProjectScope::Owner, task.id(), 1, Sender::User)
        .await
        .expect("remove");
    assert_eq!(removed.decisions(), []);
    let inbox = fx.deps.messages.inbox(worker.id(), false).await;
    assert_eq!(inbox.expect("inbox").len(), 2);
}
