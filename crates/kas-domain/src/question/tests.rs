//! Transition table, validation, fingerprint and serde of questions.

use super::{
    AnswerSource, NewQuestion, Question, QuestionAnswer, QuestionStatus, question_fingerprint,
};
use crate::{AgentId, DomainError, MemoryRecordId, MessageId, ProjectId, QuestionId, TaskId};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

fn ids() -> (QuestionId, ProjectId, AgentId) {
    (
        QuestionId::from_uuid(Uuid::from_u128(1)),
        ProjectId::from_uuid(Uuid::from_u128(2)),
        AgentId::from_uuid(Uuid::from_u128(3)),
    )
}

fn open_question() -> Question {
    let (id, project, asker) = ids();
    Question::new(
        id,
        NewQuestion {
            project,
            task: Some(TaskId::from_uuid(Uuid::from_u128(4))),
            asker,
            text: "  Where is the lock?  ".into(),
            context: Some("  kas-store  ".into()),
            blocking: true,
        },
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("question")
}

fn later() -> OffsetDateTime {
    OffsetDateTime::UNIX_EPOCH + Duration::seconds(1)
}

fn sample_answer(source: AnswerSource) -> QuestionAnswer {
    QuestionAnswer::new("Use the store lock.".into(), source, later()).expect("answer")
}

fn draft(project: ProjectId, asker: AgentId, text: String, context: Option<String>) -> NewQuestion {
    NewQuestion {
        project,
        task: None,
        asker,
        text,
        context,
        blocking: false,
    }
}

fn assert_invalid_new(input: NewQuestion, field: &'static str) {
    let (id, _, _) = ids();
    assert!(matches!(
        Question::new(id, input, OffsetDateTime::UNIX_EPOCH),
        Err(DomainError::Invalid { field: got, .. }) if got == field
    ));
}

#[test]
fn fingerprint_trims_lowercases_and_collapses_space() {
    assert_eq!(
        question_fingerprint("  Where   IS\tthe lock?  "),
        "where is the lock?"
    );
}

#[test]
fn new_trims_and_sets_fingerprint() {
    let question = open_question();
    assert_eq!(question.text(), "Where is the lock?");
    assert_eq!(question.context(), Some("kas-store"));
    assert_eq!(question.fingerprint(), "where is the lock?");
    assert_eq!(question.status(), QuestionStatus::Open);
    assert!(question.is_open());
}

#[test]
fn length_validation() {
    let (_, project, asker) = ids();
    let at = OffsetDateTime::UNIX_EPOCH;
    assert_invalid_new(draft(project, asker, "   ".into(), None), "text");
    assert_invalid_new(draft(project, asker, "x".repeat(2001), None), "text");
    assert_invalid_new(
        draft(project, asker, "ok".into(), Some("   ".into())),
        "context",
    );
    assert_invalid_new(
        draft(project, asker, "ok".into(), Some("y".repeat(4001))),
        "context",
    );
    assert!(matches!(
        QuestionAnswer::new(String::new(), AnswerSource::User, at),
        Err(DomainError::Invalid {
            field: "answer",
            ..
        })
    ));
    assert!(matches!(
        QuestionAnswer::new("z".repeat(4001), AnswerSource::User, at),
        Err(DomainError::Invalid {
            field: "answer",
            ..
        })
    ));
    let mut question = open_question();
    assert!(matches!(
        question.escalate(Some("n".repeat(501)), later()),
        Err(DomainError::Invalid { field: "note", .. })
    ));
    let mut empty_note = open_question();
    assert!(empty_note.escalate(Some("   ".into()), later()).is_ok());
    assert_eq!(empty_note.escalate_note(), None);
}

#[test]
fn legal_and_illegal_transitions() {
    let at = later();
    let answer = sample_answer(AnswerSource::Coordinator);

    let mut open_answer = open_question();
    assert!(open_answer.answer(answer.clone(), at).is_ok());
    assert_eq!(open_answer.status(), QuestionStatus::Answered);
    assert!(!open_answer.is_open());

    let mut escalated = open_question();
    assert!(escalated.escalate(Some("need user".into()), at).is_ok());
    assert_eq!(escalated.status(), QuestionStatus::Escalated);
    assert!(escalated.is_open());
    assert!(escalated.answer(answer.clone(), at).is_ok());

    let mut expire_open = open_question();
    assert!(expire_open.expire(at).is_ok());
    let mut expire_esc = open_question();
    assert!(expire_esc.escalate(None, at).is_ok());
    assert!(expire_esc.expire(at).is_ok());

    let mut cancel_open = open_question();
    assert!(cancel_open.cancel(at).is_ok());
    let mut cancel_esc = open_question();
    assert!(cancel_esc.escalate(None, at).is_ok());
    assert!(cancel_esc.cancel(at).is_ok());

    assert_illegal_from_open_closed();
}

fn assert_illegal_from_open_closed() {
    let at = later();
    let answer = sample_answer(AnswerSource::User);
    let closed = [
        close_with(|q| q.answer(answer.clone(), at)),
        close_with(|q| q.expire(at)),
        close_with(|q| q.cancel(at)),
    ];
    for mut question in closed.into_iter().flatten() {
        assert!(matches!(
            question.answer(answer.clone(), at),
            Err(DomainError::InvalidTransition { .. })
        ));
        assert!(matches!(
            question.escalate(None, at),
            Err(DomainError::InvalidTransition { .. })
        ));
        assert!(matches!(
            question.expire(at),
            Err(DomainError::InvalidTransition { .. })
        ));
        assert!(matches!(
            question.cancel(at),
            Err(DomainError::InvalidTransition { .. })
        ));
    }
    let mut escalated = open_question();
    assert!(escalated.escalate(None, at).is_ok());
    assert!(matches!(
        escalated.escalate(None, at),
        Err(DomainError::InvalidTransition { .. })
    ));
}

fn close_with(apply: impl FnOnce(&mut Question) -> Result<(), DomainError>) -> Option<Question> {
    let mut question = open_question();
    apply(&mut question).ok()?;
    Some(question)
}

#[test]
fn inbox_message_is_stored() {
    let mut question = open_question();
    let message = MessageId::from_uuid(Uuid::from_u128(9));
    question.set_inbox_message(message);
    assert_eq!(question.inbox_message(), Some(message));
}

#[test]
fn serde_round_trip_each_answer_source() {
    let sources = [
        AnswerSource::Coordinator,
        AnswerSource::Memory {
            record: MemoryRecordId::from_uuid(Uuid::from_u128(11)),
        },
        AnswerSource::Agent {
            id: AgentId::from_uuid(Uuid::from_u128(12)),
        },
        AnswerSource::User,
        AnswerSource::Previous {
            question: QuestionId::from_uuid(Uuid::from_u128(13)),
        },
    ];
    for source in sources {
        let mut question = open_question();
        let answer = sample_answer(source);
        question.answer(answer, later()).expect("answer");
        let json = serde_json::to_value(&question).expect("encode");
        let decoded: Question = serde_json::from_value(json).expect("decode");
        assert_eq!(decoded, question);
    }
}

fn option(label: &str, recommended: bool) -> super::QuestionOption {
    super::QuestionOption {
        label: label.into(),
        description: None,
        recommended,
    }
}

#[test]
fn options_are_bounded_and_distinct() {
    let invalid = |options: Vec<super::QuestionOption>| {
        assert!(open_question().offer(options, false, later()).is_err());
    };
    invalid((0..6).map(|n| option(&n.to_string(), false)).collect());
    invalid(vec![option("Yes", false), option(" yes ", false)]);
    invalid(vec![option("Yes", true), option("No", true)]);
    invalid(vec![option(&"a".repeat(81), false)]);
    invalid(vec![super::QuestionOption {
        description: Some("d".repeat(201)),
        ..option("Yes", false)
    }]);
}

#[test]
fn offered_options_are_kept() {
    let mut question = open_question();
    question
        .offer(vec![option(" Push ", true)], false, later())
        .expect("options");
    question
        .offer(vec![option("Other", false)], true, later())
        .expect("ignored");
    assert_eq!(question.options()[0].label, "Push");
    assert!(!question.multiple());
}

#[test]
fn a_user_answer_names_the_choice_and_the_own_words() {
    let mut question = open_question();
    question
        .offer(vec![option("A", false), option("B", false)], true, later())
        .expect("options");
    let answer = question
        .user_answer(vec![1, 0], " but later ", later())
        .expect("answer");
    assert_eq!(answer.text(), "B, A; but later");
    assert_eq!(answer.chosen(), [1, 0]);
    assert_eq!(answer.own_text(), Some("but later"));
    assert!(question.user_answer(vec![], "  ", later()).is_err());
    assert!(question.user_answer(vec![2], "", later()).is_err());
    assert!(question.user_answer(vec![0, 0], "", later()).is_err());
}

#[test]
fn askers_join_and_leave() {
    let mut question = open_question();
    let (_, _, first) = ids();
    let second = AgentId::from_uuid(Uuid::from_u128(9));
    let mut ask = question.asks()[0].clone();
    ask.agent = second;
    question.join(ask, later()).expect("join");
    assert_eq!(question.asks().len(), 2);
    assert!(question.leave(first, later()).is_some());
    assert!(question.leave(first, later()).is_none());
    assert!(!question.unwanted());
    assert!(question.leave(second, later()).is_some());
    assert!(question.unwanted());
}

#[test]
fn a_question_stored_without_askers_is_waited_for_by_its_asker() {
    let mut stored = serde_json::to_value(open_question()).expect("json");
    for field in ["asks", "options", "multiple"] {
        stored.as_object_mut().expect("object").remove(field);
    }
    let loaded: Question = serde_json::from_value(stored).expect("question");
    let asks = loaded.asks();
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].agent, loaded.asker());
    assert_eq!(asks[0].group.to_string(), loaded.id().to_string());
}
