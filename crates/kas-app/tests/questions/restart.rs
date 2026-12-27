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
