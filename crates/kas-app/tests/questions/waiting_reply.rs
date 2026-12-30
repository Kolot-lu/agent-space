//! A coordinator reply that ends with a question reaches "Needs you" without `ask_user`.

use crate::support::{Fx, fx};
use kas_app::{AppEvent, Clock, EventStream, ProjectScope, UserQuestion, WAITING_REPLY_CONTEXT};
use kas_domain::{MessageKind, Question, QuestionStatus};
use std::time::Duration;

const ENDS_WITH_QUESTION: &str = "The build output takes 42 GB.\n\nMay I delete it?";

async fn open_items(fx: &Fx) -> Vec<Question> {
    fx.service.list(fx.project, true, 20).await.expect("list")
}

async fn notices(events: &mut Box<dyn EventStream>) -> Vec<u32> {
    let mut counts = Vec::new();
    while let Ok(Some(event)) = tokio::time::timeout(Duration::from_millis(20), events.next()).await
    {
        if let AppEvent::QuestionsForUser { count, .. } = event {
            counts.push(count);
        }
    }
    counts
}

/// The turn ended; it began just now, so nothing asked before counts as asked in it.
async fn turn_ended(fx: &Fx, reply: &str) {
    turn_ended_since(fx, reply, fx.clock.now()).await;
}

async fn turn_ended_since(fx: &Fx, reply: &str, started: time::OffsetDateTime) {
    fx.service
        .coordinator_turn_ended(fx.coordinator, Some(reply), started)
        .await
        .expect("turn end");
}

#[tokio::test]
async fn a_closing_question_becomes_one_item_and_one_notification() {
    let fx = fx().await;
    let mut events = fx.deps.bus.subscribe();
    turn_ended(&fx, ENDS_WITH_QUESTION).await;
    let items = open_items(&fx).await;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].text(), "May I delete it?");
    assert_eq!(items[0].context(), Some(WAITING_REPLY_CONTEXT));
    assert_eq!(items[0].status(), QuestionStatus::Escalated);
    assert_eq!(notices(&mut events).await, [1]);
}

#[tokio::test]
async fn a_question_asked_in_the_turn_adds_no_second_item() {
    // The store decides, whatever the tool call was titled in the provider's timeline.
    let fx = fx().await;
    let started = fx.clock.now();
    fx.clock.advance(Duration::from_secs(5));
    fx.service
        .ask_user(
            fx.coordinator,
            vec![UserQuestion {
                text: "Which branch?".into(),
                ..UserQuestion::default()
            }],
        )
        .await
        .expect("ask_user");
    turn_ended_since(&fx, ENDS_WITH_QUESTION, started).await;
    let items = open_items(&fx).await;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].text(), "Which branch?");
}

#[tokio::test]
async fn a_question_from_an_earlier_turn_does_not_hide_this_one() {
    let fx = fx().await;
    fx.service
        .ask_user(
            fx.coordinator,
            vec![UserQuestion {
                text: "Which branch?".into(),
                ..UserQuestion::default()
            }],
        )
        .await
        .expect("ask_user");
    fx.clock.advance(Duration::from_secs(5));
    turn_ended(&fx, ENDS_WITH_QUESTION).await;
    assert_eq!(open_items(&fx).await.len(), 2);
}

#[tokio::test]
async fn a_question_in_a_code_block_or_in_the_middle_is_not_filed() {
    let fx = fx().await;
    turn_ended(&fx, "Try this:\n\n```\nwhy?\n```").await;
    turn_ended(&fx, "Why is it slow?\n\nIt is done.").await;
    assert_eq!(open_items(&fx).await.len(), 0);
}

#[tokio::test]
async fn a_reply_in_the_feed_resolves_it_without_mail_to_the_coordinator() {
    let fx = fx().await;
    turn_ended(&fx, ENDS_WITH_QUESTION).await;
    fx.service
        .close_waiting_replies(fx.coordinator)
        .await
        .expect("close");
    assert_eq!(open_items(&fx).await.len(), 0);
    let mail = fx
        .deps
        .messages
        .inbox(fx.coordinator, false)
        .await
        .expect("inbox");
    assert!(mail.iter().all(|m| m.kind() != MessageKind::Answer));
}

#[tokio::test]
async fn the_next_reply_without_a_question_resolves_it() {
    let fx = fx().await;
    turn_ended(&fx, ENDS_WITH_QUESTION).await;
    turn_ended(&fx, "Understood, going on.").await;
    assert_eq!(open_items(&fx).await.len(), 0);
}

#[tokio::test]
async fn answering_it_resolves_it() {
    let fx = fx().await;
    turn_ended(&fx, ENDS_WITH_QUESTION).await;
    let id = open_items(&fx).await[0].id();
    fx.service
        .answer_as_user(ProjectScope::Owner, id, Vec::new(), "yes".into(), None)
        .await
        .expect("answer");
    assert_eq!(open_items(&fx).await.len(), 0);
}

#[tokio::test]
async fn the_same_question_in_the_next_turn_stays_one_item() {
    let fx = fx().await;
    turn_ended(&fx, ENDS_WITH_QUESTION).await;
    turn_ended(&fx, ENDS_WITH_QUESTION).await;
    assert_eq!(open_items(&fx).await.len(), 1);
}
