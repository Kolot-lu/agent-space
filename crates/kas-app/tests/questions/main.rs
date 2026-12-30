//! [`QuestionService`](kas_app::QuestionService) tests on in-memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod restart;
mod scope;
mod support;
mod user;
mod waiting_reply;

use kas_app::{AskResult, FeedRepo, ProjectScope, SaveAs};
use kas_domain::{
    AgentCommand, AnswerSource, FeedKind, MemoryKind, MessageKind, NewRecord, QuestionStatus,
    RecordStatus, RuleScope, RuleSource, Sender,
};
use std::time::Duration;
use support::{filed_id, fx, inbox_kinds};

#[tokio::test]
async fn previous_answer_returns_at_once_without_coordinator_mail() {
    let fx = fx().await;
    let first = filed_id(
        fx.service
            .ask(fx.worker, "Where is the lock?".into(), None, false)
            .await
            .expect("ask"),
    );
    fx.service
        .answer(
            ProjectScope::Owner,
            first,
            "In kas-store.".into(),
            AnswerSource::Coordinator,
            None,
        )
        .await
        .expect("answer");
    let before = inbox_kinds(&fx, fx.coordinator).await;
    let reused = fx
        .service
        .ask(fx.other, "where is the lock?".into(), None, false)
        .await
        .expect("reuse");
    match reused {
        AskResult::Answered { source, text, .. } => {
            assert_eq!(text, "In kas-store.");
            assert!(matches!(source, AnswerSource::Previous { question } if question == first));
        }
        other => panic!("expected previous answer, got {other:?}"),
    }
    assert_eq!(inbox_kinds(&fx, fx.coordinator).await, before);
}

#[tokio::test]
async fn previous_answer_older_than_window_files_again() {
    let fx = fx().await;
    let first = filed_id(
        fx.service
            .ask(fx.worker, "Need the path".into(), None, false)
            .await
            .expect("ask"),
    );
    fx.service
        .answer(
            ProjectScope::Owner,
            first,
            "Use src.".into(),
            AnswerSource::User,
            None,
        )
        .await
        .expect("answer");
    fx.clock.advance(Duration::from_hours(744));
    let again = fx
        .service
        .ask(fx.other, "Need the path".into(), None, false)
        .await
        .expect("again");
    assert!(matches!(again, AskResult::Filed { .. }));
}

#[tokio::test]
async fn memory_hit_never_auto_answers_and_is_listed() {
    let fx = fx().await;
    fx.memory
        .remember(
            fx.project,
            Sender::User,
            NewRecord {
                kind: MemoryKind::Fact,
                title: "Store lock lives in kas-store".into(),
                body: "The store lock lives in kas-store.".into(),
                tags: Vec::new(),
                links: Vec::new(),
            },
        )
        .await
        .expect("remember");
    let result = fx
        .service
        .ask(fx.worker, "Where is the store lock?".into(), None, false)
        .await
        .expect("ask");
    match result {
        AskResult::Filed { related, .. } => {
            assert!(related.iter().any(|(_, title)| title.contains("kas-store")));
        }
        other => panic!("expected filed, got {other:?}"),
    }
}

#[tokio::test]
async fn fourth_open_question_is_rejected() {
    let fx = fx().await;
    for text in ["one", "two", "three"] {
        fx.service
            .ask(fx.worker, text.into(), None, false)
            .await
            .expect("ask");
    }
    let err = fx
        .service
        .ask(fx.worker, "four".into(), None, false)
        .await
        .expect_err("cap");
    assert!(err.to_string().contains("too many open questions"));
}

#[tokio::test]
async fn repeat_while_open_returns_same_id_and_note() {
    let fx = fx().await;
    let first = filed_id(
        fx.service
            .ask(fx.worker, "Same question".into(), None, false)
            .await
            .expect("ask"),
    );
    let again = fx
        .service
        .ask(fx.worker, "same question".into(), None, false)
        .await
        .expect("repeat");
    assert_eq!(filed_id(again), first);
    let notes = fx
        .deps
        .messages
        .inbox(fx.coordinator, false)
        .await
        .expect("inbox");
    assert!(notes.iter().any(|message| {
        message.kind() == MessageKind::Note && message.body().contains("repeat question from")
    }));
}

#[tokio::test]
async fn blocking_answer_during_wait_sends_no_answer_mail() {
    let fx = fx().await;
    let service = std::sync::Arc::clone(&fx.service);
    let worker = fx.worker;
    let ask = tokio::spawn(async move { service.ask(worker, "Block me".into(), None, true).await });
    let id = wait_open(&fx).await;
    fx.service
        .answer(
            ProjectScope::Owner,
            id,
            "Here.".into(),
            AnswerSource::Coordinator,
            None,
        )
        .await
        .expect("answer");
    let result = ask.await.expect("join").expect("ask");
    match result {
        AskResult::Answered { text, .. } => assert_eq!(text, "Here."),
        other => panic!("expected answered, got {other:?}"),
    }
    assert!(
        !inbox_kinds(&fx, fx.worker)
            .await
            .contains(&MessageKind::Answer)
    );
}

#[tokio::test]
async fn blocking_timeout_leaves_open_and_later_answer_mails() {
    let fx = fx().await;
    let result = fx
        .service
        .ask(fx.worker, "Slow one".into(), None, true)
        .await
        .expect("ask");
    let id = match result {
        AskResult::TimedOut { id } => id,
        other => panic!("expected timeout, got {other:?}"),
    };
    assert_eq!(
        fx.service
            .get(ProjectScope::Owner, id)
            .await
            .expect("get")
            .status(),
        QuestionStatus::Open
    );
    answer_then_expect_mail(&fx, id, "Later.").await;
}

#[tokio::test]
async fn dropped_wait_then_answer_sends_mail() {
    let fx = fx().await;
    let service = std::sync::Arc::clone(&fx.service);
    let worker = fx.worker;
    let ask = tokio::spawn(async move { service.ask(worker, "Drop me".into(), None, true).await });
    let id = wait_open(&fx).await;
    ask.abort();
    let _ = ask.await;
    answer_then_expect_mail(&fx, id, "After drop.").await;
}

#[tokio::test]
async fn non_blocking_answer_uses_mailbox() {
    let fx = fx().await;
    let id = filed_id(
        fx.service
            .ask(fx.worker, "Later please".into(), None, false)
            .await
            .expect("ask"),
    );
    answer_then_expect_mail(&fx, id, "Done.").await;
}

#[tokio::test]
async fn escalate_writes_feed_and_question_changed() {
    let fx = fx().await;
    let id = filed_id(
        fx.service
            .ask(fx.worker, "Need the user".into(), None, false)
            .await
            .expect("ask"),
    );
    let mut stream = fx.deps.bus.subscribe();
    fx.service
        .escalate(ProjectScope::Owner, id, None)
        .await
        .expect("escalate");
    let feed = fx.feed.list(fx.project, None, 10).await.expect("feed");
    assert!(feed.iter().any(|entry| {
        matches!(entry.kind(), FeedKind::Question { question } if *question == id)
            && entry.text().starts_with("waiting on user:")
    }));
    let mut saw = false;
    for _ in 0..8 {
        match stream.next().await {
            Some(kas_app::AppEvent::QuestionChanged { question, .. }) if question == id => {
                saw = true;
                break;
            }
            Some(_) => {}
            None => break,
        }
    }
    assert!(saw);
}

#[tokio::test]
async fn save_as_rule_stays_proposed() {
    let fx = fx().await;
    let id = filed_id(
        fx.service
            .ask(fx.worker, "How to name crates?".into(), None, false)
            .await
            .expect("ask"),
    );
    let outcome = fx
        .service
        .answer(
            ProjectScope::Owner,
            id,
            "Use kas- prefixes.".into(),
            AnswerSource::Coordinator,
            Some(SaveAs::Rule),
        )
        .await
        .expect("answer");
    assert!(outcome.save_warning.is_none());
    let listed = fx
        .rules
        .list(
            fx.project,
            kas_app::RuleFilter {
                statuses: vec![RecordStatus::Proposed, RecordStatus::Active],
                tag: None,
                scope: None,
            },
        )
        .await
        .expect("rules");
    assert!(
        listed
            .iter()
            .any(|view| view.record.status() == RecordStatus::Proposed)
    );
    assert!(
        !listed
            .iter()
            .any(|view| view.record.status() == RecordStatus::Active)
    );
}

#[tokio::test]
async fn save_as_failure_keeps_answer() {
    let fx = fx().await;
    for n in 0..5 {
        fx.rules
            .propose(
                fx.project,
                Sender::Agent { id: fx.coordinator },
                RuleSource::Coordinator,
                kas_app::RuleInput {
                    title: format!("cap {n}"),
                    body: "body".into(),
                    scope: RuleScope::Project,
                    tags: Vec::new(),
                    reason: None,
                },
            )
            .await
            .expect("propose");
    }
    let id = filed_id(
        fx.service
            .ask(fx.worker, "Save this rule".into(), None, false)
            .await
            .expect("ask"),
    );
    let outcome = fx
        .service
        .answer(
            ProjectScope::Owner,
            id,
            "Saved or not.".into(),
            AnswerSource::Coordinator,
            Some(SaveAs::Rule),
        )
        .await
        .expect("answer");
    assert_eq!(outcome.question.status(), QuestionStatus::Answered);
    assert!(outcome.save_warning.is_some());
}

#[tokio::test]
async fn asker_stop_cancels_open_questions() {
    let fx = fx().await;
    let id = filed_id(
        fx.service
            .ask(fx.worker, "Still open".into(), None, false)
            .await
            .expect("ask"),
    );
    let mut agent = fx
        .deps
        .agents
        .get(fx.worker)
        .await
        .expect("get")
        .expect("agent");
    agent.apply(AgentCommand::Stop).expect("stop");
    fx.deps.agents.save(&agent).await.expect("save");
    fx.deps.bus.publish(kas_app::AppEvent::AgentSaved { agent });
    for _ in 0..50 {
        if fx
            .service
            .get(ProjectScope::Owner, id)
            .await
            .expect("get")
            .status()
            == QuestionStatus::Cancelled
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("open question was not cancelled after the asker stopped");
}

async fn answer_then_expect_mail(fx: &support::Fx, id: kas_domain::QuestionId, text: &str) {
    fx.service
        .answer(
            ProjectScope::Owner,
            id,
            text.into(),
            AnswerSource::Coordinator,
            None,
        )
        .await
        .expect("answer");
    assert!(
        inbox_kinds(fx, fx.worker)
            .await
            .contains(&MessageKind::Answer)
    );
}

async fn wait_open(fx: &support::Fx) -> kas_domain::QuestionId {
    for _ in 0..50 {
        let open = fx.service.list(fx.project, true, 10).await.expect("list");
        if let Some(question) = open.first() {
            return question.id();
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("question was not filed");
}

#[tokio::test]
async fn removing_the_asker_cancels_its_open_question() {
    let fx = fx().await;
    let id = filed_id(
        fx.service
            .ask(fx.worker, "Which branch?".into(), None, false)
            .await
            .expect("ask"),
    );
    fx.deps
        .bus
        .publish(kas_app::AppEvent::AgentDeleted { id: fx.worker });
    let mut status = QuestionStatus::Open;
    for _ in 0..100 {
        status = fx
            .service
            .get(ProjectScope::Owner, id)
            .await
            .expect("question")
            .status();
        if status == QuestionStatus::Cancelled {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(status, QuestionStatus::Cancelled);
}
