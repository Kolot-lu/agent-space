//! The coordinator asks the user: one call is one group, one notice and one mail.

use crate::support::{Fx, filed_id, fx};
use kas_app::{AppError, AppEvent, AskResult, AskedUser, EventStream, ProjectScope, UserQuestion};
use kas_domain::{
    AgentCommand, AgentId, AnswerSource, Message, MessageKind, Question, QuestionId,
    QuestionOption, QuestionStatus, RoleName, Sender, Task, TaskCommand, TaskId, TaskSpec,
    TaskTitle,
};
use std::time::Duration;

fn plain(text: &str) -> UserQuestion {
    UserQuestion {
        text: text.into(),
        ..UserQuestion::default()
    }
}

fn choice(text: &str, labels: &[&str]) -> UserQuestion {
    UserQuestion {
        options: labels
            .iter()
            .map(|label| QuestionOption {
                label: (*label).to_owned(),
                description: None,
                recommended: false,
            })
            .collect(),
        ..plain(text)
    }
}

async fn ask_user(fx: &Fx, questions: Vec<UserQuestion>) -> Vec<AskedUser> {
    fx.service
        .ask_user(fx.coordinator, questions)
        .await
        .expect("ask_user")
        .asked
}

fn filed(asked: &AskedUser) -> QuestionId {
    match asked {
        AskedUser::Filed { id } => *id,
        other => panic!("expected filed, got {other:?}"),
    }
}

async fn reply(fx: &Fx, id: QuestionId, chosen: Vec<u32>, own: &str) {
    fx.service
        .answer_as_user(ProjectScope::Owner, id, chosen, own.into(), None)
        .await
        .expect("user answer");
}

async fn answers(fx: &Fx, agent: AgentId) -> Vec<Message> {
    let mut inbox = fx.deps.messages.inbox(agent, false).await.expect("inbox");
    inbox.retain(|message| message.kind() == MessageKind::Answer);
    inbox
}

async fn get(fx: &Fx, id: QuestionId) -> Question {
    fx.service.get(ProjectScope::Owner, id).await.expect("get")
}

/// Counts of the notices published since the last call.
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

#[tokio::test]
async fn one_call_notifies_once_and_answers_in_one_mail() {
    let fx = fx().await;
    let mut events = fx.deps.bus.subscribe();
    let asked = ask_user(
        &fx,
        vec![choice("Which store?", &["SQLite", "Files"]), plain("Name?")],
    )
    .await;
    assert_eq!(notices(&mut events).await, [2]);
    let (store, name) = (filed(&asked[0]), filed(&asked[1]));
    assert_eq!(get(&fx, store).await.status(), QuestionStatus::Escalated);

    reply(&fx, store, vec![0], "for now").await;
    assert_eq!(answers(&fx, fx.coordinator).await.len(), 0);
    reply(&fx, name, Vec::new(), "kas").await;

    let mail = answers(&fx, fx.coordinator).await;
    assert_eq!(mail.len(), 1);
    assert_eq!(mail[0].from(), &Sender::User);
    let body = mail[0].body();
    assert!(body.contains("chosen: SQLite\nown text: for now"), "{body}");
    assert!(body.contains("own text: kas"), "{body}");
}

#[tokio::test]
async fn a_dismissed_question_is_not_a_yes() {
    let fx = fx().await;
    let asked = ask_user(&fx, vec![plain("May I push?")]).await;
    fx.service
        .cancel(ProjectScope::Owner, filed(&asked[0]))
        .await
        .expect("dismiss");
    let mail = answers(&fx, fx.coordinator).await;
    assert_eq!(mail[0].from(), &Sender::User);
    assert!(
        mail[0]
            .body()
            .contains("dismissed without an answer. This is not a yes."),
        "{}",
        mail[0].body()
    );
}

#[tokio::test]
async fn an_answer_whose_delivery_fails_is_still_the_users_answer() {
    let fx = fx().await;
    let mut lead = fx.deps.agents.get(fx.coordinator).await.unwrap().unwrap();
    lead.apply(AgentCommand::Start).unwrap();
    lead.apply(AgentCommand::SessionReady).unwrap();
    fx.deps.agents.save(&lead).await.unwrap();
    let asked = ask_user(&fx, vec![plain("Push now?")]).await;
    let [AskedUser::Filed { id }] = asked[..] else {
        panic!("{asked:?}");
    };

    fx.deliverer.fail_next();
    reply(&fx, id, Vec::new(), "yes").await;

    let question = get(&fx, id).await;
    assert_eq!(question.status(), QuestionStatus::Answered);
    // Still owed, so the next start sends it.
    assert_eq!(question.asks()[0].delivered_at, None);
}

#[tokio::test]
async fn an_approval_asked_again_reaches_the_user_twice() {
    let fx = fx().await;
    let mut events = fx.deps.bus.subscribe();
    let first = filed(&ask_user(&fx, vec![plain("May I restart now?")]).await[0]);
    reply(&fx, first, Vec::new(), "yes").await;

    let told = ask_user(&fx, vec![plain("may I restart now?")]).await;
    assert!(
        matches!(&told[0], AskedUser::Answered { id, text, .. } if *id == first && text == "yes"),
        "{told:?}"
    );
    let again = UserQuestion {
        ask_again: true,
        ..plain("May I restart now?")
    };
    let second = filed(&ask_user(&fx, vec![again]).await[0]);
    assert_ne!(second, first);
    assert_eq!(get(&fx, second).await.status(), QuestionStatus::Escalated);
    assert_eq!(notices(&mut events).await, [1, 1]);
}

#[tokio::test]
async fn a_week_old_answer_is_asked_again() {
    let fx = fx().await;
    let first = filed(&ask_user(&fx, vec![plain("Which port?")]).await[0]);
    reply(&fx, first, Vec::new(), "7000").await;
    // A worker's copy of the answer must not make it look newer.
    fx.clock.advance(Duration::from_hours(144));
    let copy = fx
        .service
        .ask(fx.worker, "Which port?".into(), None, false)
        .await
        .expect("ask");
    assert!(
        matches!(
            copy,
            AskResult::Answered {
                earlier: Some(_),
                ..
            }
        ),
        "{copy:?}"
    );
    fx.clock.advance(Duration::from_hours(48));
    filed(&ask_user(&fx, vec![plain("Which port?")]).await[0]);
}

#[tokio::test]
async fn joining_a_workers_question_keeps_it_and_answers_both() {
    let fx = fx().await;
    let id = filed_id(
        fx.service
            .ask(
                fx.worker,
                "Drop the table?".into(),
                Some("v45".into()),
                false,
            )
            .await
            .expect("ask"),
    );
    let mut events = fx.deps.bus.subscribe();
    let asked = ask_user(&fx, vec![choice("drop the table?", &["Yes", "No"])]).await;
    assert_eq!(asked, [AskedUser::Joined { id }]);
    assert_eq!(notices(&mut events).await, [1]);
    let question = get(&fx, id).await;
    assert_eq!(question.text(), "Drop the table?");
    assert_eq!(question.context(), Some("v45"));
    assert_eq!(question.options().len(), 2);
    assert_eq!(question.asks().len(), 2);

    reply(&fx, id, vec![1], "").await;
    assert_eq!(answers(&fx, fx.coordinator).await.len(), 1);
    assert_eq!(answers(&fx, fx.worker).await.len(), 1);
}

#[tokio::test]
async fn a_second_worker_waits_for_the_first_workers_question() {
    let fx = fx().await;
    let first = filed_id(
        fx.service
            .ask(fx.worker, "Where is the schema?".into(), None, false)
            .await
            .expect("ask"),
    );
    let second = filed_id(
        fx.service
            .ask(fx.other, "where is the schema?".into(), None, false)
            .await
            .expect("join"),
    );
    assert_eq!(first, second);
    fx.service
        .answer(
            ProjectScope::Owner,
            first,
            "kas-store".into(),
            AnswerSource::Coordinator,
            None,
        )
        .await
        .expect("answer");
    for agent in [fx.worker, fx.other] {
        let mail = answers(&fx, agent).await;
        assert_eq!(mail.len(), 1);
        assert_eq!(mail[0].body(), "kas-store");
    }
}

#[tokio::test]
async fn withdrawing_releases_the_rest_of_the_call() {
    let fx = fx().await;
    let asked = ask_user(&fx, vec![plain("Color?"), plain("Size?")]).await;
    let (color, size) = (filed(&asked[0]), filed(&asked[1]));
    let refused = fx
        .service
        .answer(
            ProjectScope::Owner,
            color,
            "blue".into(),
            AnswerSource::Coordinator,
            None,
        )
        .await;
    assert!(
        matches!(refused, Err(AppError::Validation(_))),
        "{refused:?}"
    );

    reply(&fx, color, Vec::new(), "blue").await;
    fx.service
        .withdraw(fx.coordinator, size, None)
        .await
        .expect("withdraw");
    assert_eq!(get(&fx, size).await.status(), QuestionStatus::Cancelled);
    let mail = answers(&fx, fx.coordinator).await;
    assert_eq!(mail.len(), 1);
    assert!(!mail[0].body().contains("Size?"), "{}", mail[0].body());
}

#[tokio::test]
async fn withdraw_can_join_another_question() {
    let fx = fx().await;
    let theirs = filed_id(
        fx.service
            .ask(fx.worker, "Which database?".into(), None, false)
            .await
            .expect("ask"),
    );
    let mine = filed(&ask_user(&fx, vec![plain("What do we store in?")]).await[0]);
    fx.service
        .withdraw(fx.coordinator, mine, Some(theirs))
        .await
        .expect("join");
    assert_eq!(get(&fx, mine).await.status(), QuestionStatus::Cancelled);
    assert_eq!(get(&fx, theirs).await.status(), QuestionStatus::Escalated);
    reply(&fx, theirs, Vec::new(), "SQLite").await;
    assert_eq!(answers(&fx, fx.coordinator).await.len(), 1);
}

#[tokio::test]
async fn a_stopped_agent_leaves_what_waits_for_the_user() {
    let fx = fx().await;
    let id = filed_id(
        fx.service
            .ask(fx.worker, "Only the user knows".into(), None, false)
            .await
            .expect("ask"),
    );
    fx.service
        .escalate(ProjectScope::Owner, id, None)
        .await
        .expect("escalate");
    let open = filed_id(
        fx.service
            .ask(fx.worker, "Coordinator knows".into(), None, false)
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
    fx.deps.bus.publish(AppEvent::AgentSaved { agent });
    closed(&fx, open).await;
    assert_eq!(get(&fx, id).await.status(), QuestionStatus::Escalated);
}

#[tokio::test]
async fn a_done_task_withdraws_what_only_it_waited_for() {
    let fx = fx().await;
    let mut task = Task::new(
        TaskId::from_uuid(fx.deps.ids.next_uuid()),
        fx.project,
        TaskTitle::new("Migrate").expect("title"),
        TaskSpec::default(),
        RoleName::new("core").expect("role"),
    );
    task.assign(Some(fx.worker));
    task.apply(TaskCommand::Start).expect("start");
    fx.deps.tasks.save(&task).await.expect("save");
    let id = filed_id(
        fx.service
            .ask(fx.worker, "About this task".into(), None, false)
            .await
            .expect("ask"),
    );
    task.apply(TaskCommand::SubmitForReview).expect("submit");
    task.apply(TaskCommand::Approve).expect("approve");
    fx.deps.bus.publish(AppEvent::TaskSaved { task });
    closed(&fx, id).await;
    assert_eq!(get(&fx, id).await.status(), QuestionStatus::Cancelled);
}

#[tokio::test]
async fn the_coordinator_has_at_most_twelve_open_questions() {
    let fx = fx().await;
    for call in 0..3 {
        let questions = (0..4).map(|n| plain(&format!("q{call}{n}"))).collect();
        ask_user(&fx, questions).await;
    }
    let refused = fx
        .service
        .ask_user(fx.coordinator, vec![plain("one too many")])
        .await;
    assert!(
        matches!(refused, Err(AppError::Validation(_))),
        "{refused:?}"
    );
}

async fn closed(fx: &Fx, id: QuestionId) {
    for _ in 0..50 {
        if !get(fx, id).await.is_open() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("question stayed open");
}
