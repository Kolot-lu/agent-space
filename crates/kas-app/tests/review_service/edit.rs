//! Changing a task's text: the history, the note to the assignee and work in review.

#![allow(clippy::panic)]

use super::*;
use kas_domain::Task;

async fn edit(
    fx: &Fixture,
    task: &Task,
    title: Option<&str>,
    description: Option<&str>,
    by: Sender,
) -> AppResult<kas_app::EditedTask> {
    fx.review
        .edit_task(
            ProjectScope::Owner,
            task.id(),
            title.map(|title| TaskTitle::new(title).expect("title")),
            description.map(str::to_owned),
            by,
        )
        .await
}

async fn inbox(fx: &Fixture, agent: AgentId) -> Vec<Message> {
    fx.deps.messages.inbox(agent, false).await.expect("inbox")
}

#[tokio::test]
async fn the_assignee_gets_one_note_with_what_changed() {
    let fx = fixture().await;
    let coordinator = seed_coord(&fx).await;
    let worker = seed_worktree_worker(&fx).await;
    let task = task_in_review(&fx, Some(worker.id())).await;
    let by = Sender::Agent {
        id: coordinator.id(),
    };

    let edited = edit(&fx, &task, Some("Ship it"), Some("All of it."), by.clone())
        .await
        .expect("edit");

    assert!(edited.changed);
    assert!(edited.task.text_changed_after_hand_in());
    assert_eq!(edited.task.edits()[0].by, by);
    let [note] = &inbox(&fx, worker.id()).await[..] else {
        panic!("one note");
    };
    assert_eq!(note.kind(), MessageKind::Note);
    assert!(note.body().contains("Old title: Ship feature"));
    assert!(note.body().contains("New description:\nAll of it."));
}

#[tokio::test]
async fn a_change_of_nothing_is_quiet() {
    let fx = fixture().await;
    let worker = seed_worktree_worker(&fx).await;
    let task = task_in_review(&fx, Some(worker.id())).await;

    let edited = edit(&fx, &task, Some("Ship feature"), None, Sender::User)
        .await
        .expect("edit");

    assert!(!edited.changed);
    assert!(!edited.task.text_changed_after_hand_in());
    assert_eq!(edited.task.edits(), []);
    assert_eq!(inbox(&fx, worker.id()).await.len(), 0);
}

#[tokio::test]
async fn an_agent_is_not_told_about_its_own_change_and_a_removed_one_not_at_all() {
    let fx = fixture().await;
    let mut worker = seed_worktree_worker(&fx).await;
    let task = task_in_review(&fx, Some(worker.id())).await;
    let own = Sender::Agent { id: worker.id() };

    edit(&fx, &task, Some("Mine"), None, own)
        .await
        .expect("own edit");
    worker.remove(OffsetDateTime::UNIX_EPOCH).expect("remove");
    fx.deps.agents.save(&worker).await.expect("save");
    edit(&fx, &task, Some("Later"), None, Sender::User)
        .await
        .expect("edit");

    assert_eq!(inbox(&fx, worker.id()).await.len(), 0);
}

#[tokio::test]
async fn a_done_task_keeps_its_text() {
    let fx = fixture().await;
    let task = task_in_review(&fx, None).await;
    assert_approve_done(&fx.review, &fx, task.id(), None).await;

    let refused = edit(&fx, &task, Some("Too late"), None, Sender::User).await;

    assert!(matches!(refused, Err(AppError::Domain(_))), "{refused:?}");
}
