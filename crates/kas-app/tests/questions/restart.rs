//! Answers that a restart left unsent are sent by the next daemon.

use crate::support::fx;
use kas_domain::{AnswerSource, MessageKind, NewQuestion, Question, QuestionAnswer, QuestionId};
use std::time::Duration;

#[tokio::test]
async fn an_answer_saved_but_not_mailed_is_mailed_on_start() {
    let fx = fx().await;
    let at = fx.deps.clock.now();
    let mut question = Question::new(
        QuestionId::from_uuid(fx.deps.ids.next_uuid()),
        NewQuestion {
            project: fx.project,
            task: None,
            asker: fx.coordinator,
            text: "Left over".into(),
            context: None,
            blocking: false,
        },
        at,
    )
    .expect("question");
    let answer = QuestionAnswer::new("yes".into(), AnswerSource::User, at).expect("answer");
    question.answer(answer, at).expect("answered");
    fx.questions.save(&question).await.expect("save");

    let _restarted = fx.restart();
    for _ in 0..50 {
        let inbox = fx
            .deps
            .messages
            .inbox(fx.coordinator, false)
            .await
            .expect("inbox");
        if inbox
            .iter()
            .any(|message| message.kind() == MessageKind::Answer)
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the answer was not sent");
}

#[tokio::test]
async fn an_answer_owed_to_a_removed_agent_counts_as_delivered() {
    let fx = fx().await;
    let at = fx.deps.clock.now();
    let id = QuestionId::from_uuid(fx.deps.ids.next_uuid());
    let mut question = Question::new(
        id,
        NewQuestion {
            project: fx.project,
            task: None,
            asker: fx.worker,
            text: "Left over".into(),
            context: None,
            blocking: false,
        },
        at,
    )
    .expect("question");
    let answer = QuestionAnswer::new("yes".into(), AnswerSource::User, at).expect("answer");
    question.answer(answer, at).expect("answered");
    fx.questions.save(&question).await.expect("save");
    let agents = &fx.deps.agents;
    let mut worker = agents.get(fx.worker).await.expect("get").expect("agent");
    worker.remove(at).expect("remove");
    agents.save(&worker).await.expect("save");

    let _restarted = fx.restart();
    let mut delivered = false;
    for _ in 0..100 {
        let stored = fx.questions.get(id).await.expect("get").expect("question");
        delivered = stored
            .ask_of(fx.worker)
            .is_some_and(|ask| ask.delivered_at.is_some());
        if delivered {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(delivered, "the answer stayed owed");
    let inbox = fx
        .deps
        .messages
        .inbox(fx.worker, false)
        .await
        .expect("inbox");
    assert_eq!(inbox.len(), 0);
}
