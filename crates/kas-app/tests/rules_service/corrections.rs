//! Repeated review comments become a Correction proposal.

use super::support::{fx, input, question_count, rules_changed};
use kas_app::{Clock, RuleFilter};
use kas_domain::{
    Message, MessageId, MessageKind, Recipient, RecordStatus, RuleScope, RuleSource, Sender,
    TaskId, TaskSpec, TaskTitle,
};

const COMMENT: &str = "Always add a regression test for the failing path.";
const SIMILAR: &str = "Always add a regression test for this failing path.";
const OTHER: &str = "Rename the local variable to match the domain type.";

#[tokio::test]
async fn two_similar_comments_on_two_tasks_propose_a_correction_rule() {
    let fx = fx().await;
    let second = pair_with_earlier(&fx, "Alpha", "Beta", COMMENT).await;
    let before_questions = question_count(&fx).await;
    let before_events = rules_changed(&fx);
    let view = note(&fx, second, SIMILAR).await.expect("proposal");
    assert_eq!(view.meta.source(), RuleSource::Correction);
    assert_eq!(view.meta.proposed_by(), &Sender::System);
    assert_eq!(view.meta.reason(), Some("Same review comment 2 times"));
    assert_eq!(view.record.status(), RecordStatus::Proposed);
    assert_eq!(view.meta.scope(), &RuleScope::Project);
    assert_eq!(view.record.tags(), [] as [String; 0]);
    let body = view.record.body();
    assert!(body.starts_with(SIMILAR), "{body}");
    assert!(
        body.contains("Seen in reviews of: \"Beta\", \"Alpha\""),
        "{body}"
    );
    assert_eq!(question_count(&fx).await, before_questions + 1);
    assert_eq!(rules_changed(&fx), before_events + 1);
}

#[tokio::test]
async fn three_tasks_count_three_times_in_the_reason() {
    let fx = fx().await;
    let _ = task_named(&fx, "One").await;
    let _ = task_named(&fx, "Two").await;
    let third = task_named(&fx, "Three").await;
    seed_correction(&fx, "One", COMMENT).await;
    seed_correction(&fx, "Two", COMMENT).await;
    let view = note(&fx, third, COMMENT).await.expect("proposal");
    assert_eq!(view.meta.reason(), Some("Same review comment 3 times"));
    let body = view.record.body();
    for title in ["Three", "One", "Two"] {
        assert!(body.contains(&format!("\"{title}\"")), "{body}");
    }
}

#[tokio::test]
async fn comments_on_the_same_task_twice_propose_nothing() {
    let fx = fx().await;
    let task = task_named(&fx, "Solo").await;
    seed_correction(&fx, "Solo", COMMENT).await;
    assert_none(&fx, task, SIMILAR).await;
}

#[tokio::test]
async fn dissimilar_comments_propose_nothing() {
    let fx = fx().await;
    let second = pair_with_earlier(&fx, "Alpha", "Beta", COMMENT).await;
    assert_none(&fx, second, OTHER).await;
}

#[tokio::test]
async fn existing_active_rule_with_the_same_text_blocks_the_proposal() {
    let fx = fx().await;
    let second = pair_with_earlier(&fx, "Alpha", "Beta", COMMENT).await;
    fx.rules
        .add_by_user(fx.project, input(COMMENT, COMMENT, RuleScope::Project))
        .await
        .expect("active");
    assert_none(&fx, second, COMMENT).await;
}

async fn pair_with_earlier(
    fx: &super::support::Fx,
    earlier: &str,
    current: &str,
    comment: &str,
) -> TaskId {
    let _ = task_named(fx, earlier).await;
    let second = task_named(fx, current).await;
    seed_correction(fx, earlier, comment).await;
    second
}

async fn note(fx: &super::support::Fx, task: TaskId, comment: &str) -> Option<kas_app::RuleView> {
    fx.rules
        .note_correction(fx.project, task, comment)
        .await
        .expect("note")
}

async fn assert_none(fx: &super::support::Fx, task: TaskId, comment: &str) {
    assert!(note(fx, task, comment).await.is_none());
    assert_eq!(proposed(fx).await, [] as [kas_app::RuleView; 0]);
}

async fn task_named(fx: &super::support::Fx, title: &str) -> TaskId {
    fx.tasks
        .create(
            fx.project,
            TaskTitle::new(title).expect("title"),
            TaskSpec::default(),
            kas_domain::RoleName::new("core").expect("role"),
        )
        .await
        .expect("task")
        .id()
}

async fn seed_correction(fx: &super::support::Fx, title: &str, comment: &str) {
    let message = Message::new(
        MessageId::from_uuid(fx.deps.ids.next_uuid()),
        fx.project,
        Sender::User,
        Recipient::Broadcast,
        MessageKind::Note,
        "changes requested".into(),
        format!("Changes requested on \"{title}\": {comment}"),
        None,
        fx.clock.now(),
    )
    .expect("message");
    fx.deps.messages.save(&message).await.expect("save");
}

async fn proposed(fx: &super::support::Fx) -> Vec<kas_app::RuleView> {
    fx.rules
        .list(
            fx.project,
            RuleFilter {
                statuses: vec![RecordStatus::Proposed],
                tag: None,
                scope: None,
            },
        )
        .await
        .expect("list")
}
