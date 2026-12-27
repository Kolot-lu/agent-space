//! Behaviour suite for [`QuestionRepo`].

use crate::ports::{ProjectRepo, QuestionRepo};
use crate::testing::suites::helpers::{save_suite_project, unwrap_ok};
use kas_domain::{
    AgentId, AnswerSource, ProjectId, Question, QuestionAnswer, QuestionAsk, QuestionGroupId,
    QuestionId, QuestionStatus, TaskId,
};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Runs the generic question-repo checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn QuestionRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(71));
    let other = ProjectId::from_uuid(Uuid::from_u128(72));
    save_suite_project(projects, project, "AskAlpha", "question-suite-a").await;
    save_suite_project(projects, other, "AskBeta", "question-suite-b").await;
    let missing = QuestionId::from_uuid(Uuid::from_u128(80));
    assert!(unwrap_ok(repo.get(missing).await).flatten().is_none());

    let Some(first) = seed_rows(repo, project, other).await else {
        return;
    };
    assert_lists(repo, project, other).await;
    let answer_at = OffsetDateTime::UNIX_EPOCH + Duration::seconds(5);
    answer_first(repo, &first, answer_at).await;
    assert_open_and_fingerprint(repo, project, &first, answer_at).await;
    assert_waiting(repo, project, &first).await;
}

/// Joining, groups and what still has to reach the agents who waited.
async fn assert_waiting(repo: &dyn QuestionRepo, project: ProjectId, first: &Question) {
    let other_agent = AgentId::from_uuid(Uuid::from_u128(77));
    let group = QuestionGroupId::from_uuid(Uuid::from_u128(78));
    let at = OffsetDateTime::UNIX_EPOCH + Duration::seconds(9);
    let open = unwrap_ok(repo.list_by_project(project, true, 10).await).unwrap_or_default();
    // Joined in the opposite order of their age: the group keeps the order of asking.
    for (position, question) in (0..).zip(&open) {
        let mut asked_too = question.clone();
        let ask = QuestionAsk {
            agent: other_agent,
            task: None,
            group,
            position,
            delivered_at: None,
        };
        assert!(asked_too.join(ask, at).is_ok());
        assert!(repo.save(&asked_too).await.is_ok());
    }
    let waited = unwrap_ok(repo.list_open_by_asker(other_agent).await).unwrap_or_default();
    assert_eq!(texts(&waited), ["second question", "third question"]);
    let grouped = unwrap_ok(repo.list_by_group(group).await).unwrap_or_default();
    assert_eq!(texts(&grouped), ["third question", "second question"]);
    let found = unwrap_ok(
        repo.find_open_by_fingerprint(project, open[0].fingerprint())
            .await,
    )
    .flatten();
    assert_eq!(found.map(|row| row.id()), Some(open[0].id()));
    let closed = unwrap_ok(
        repo.find_open_by_fingerprint(project, first.fingerprint())
            .await,
    )
    .flatten();
    assert!(closed.is_none());

    let Some(mut left) = grouped.first().cloned() else {
        return;
    };
    assert!(left.leave(other_agent, at).is_some());
    assert!(repo.save(&left).await.is_ok());
    let grouped = unwrap_ok(repo.list_by_group(group).await).unwrap_or_default();
    assert_eq!(texts(&grouped), ["second question"]);

    let undelivered = unwrap_ok(repo.list_undelivered().await).unwrap_or_default();
    assert_eq!(texts(&undelivered), ["first question"]);
    let Some(mut told) = undelivered.first().cloned() else {
        return;
    };
    for ask in told.asks() {
        told.mark_delivered(ask.agent, at);
    }
    assert!(repo.save(&told).await.is_ok());
    let undelivered = unwrap_ok(repo.list_undelivered().await).unwrap_or_default();
    assert_eq!(undelivered.len(), 0);
}

async fn seed_rows(
    repo: &dyn QuestionRepo,
    project: ProjectId,
    other: ProjectId,
) -> Option<Question> {
    let t0 = OffsetDateTime::UNIX_EPOCH;
    let asker = AgentId::from_uuid(Uuid::from_u128(73));
    let task = TaskId::from_uuid(Uuid::from_u128(75));
    let first = must_question(1, project, Some(task), asker, t0, "first question");
    let rows = [
        first.clone(),
        must_question(
            2,
            project,
            Some(task),
            asker,
            t0 + Duration::seconds(1),
            "second question",
        ),
        must_question(
            3,
            project,
            None,
            AgentId::from_uuid(Uuid::from_u128(74)),
            t0 + Duration::seconds(1),
            "third question",
        ),
        must_question(
            4,
            other,
            None,
            AgentId::from_uuid(Uuid::from_u128(76)),
            t0 + Duration::seconds(2),
            "foreign",
        ),
    ];
    for row in rows.into_iter().flatten() {
        assert!(repo.save(&row).await.is_ok());
    }
    first
}

async fn assert_lists(repo: &dyn QuestionRepo, project: ProjectId, other: ProjectId) {
    let listed = unwrap_ok(repo.list_by_project(project, false, 10).await).unwrap_or_default();
    assert_eq!(
        texts(&listed),
        vec![
            "third question".to_owned(),
            "second question".to_owned(),
            "first question".to_owned()
        ]
    );
    let limited = unwrap_ok(repo.list_by_project(project, false, 2).await).unwrap_or_default();
    assert_eq!(
        texts(&limited),
        vec!["third question".to_owned(), "second question".to_owned()]
    );
    let other_listed = unwrap_ok(repo.list_by_project(other, false, 10).await).unwrap_or_default();
    assert_eq!(texts(&other_listed), vec!["foreign".to_owned()]);
    let by_task = unwrap_ok(
        repo.list_by_task(TaskId::from_uuid(Uuid::from_u128(75)))
            .await,
    )
    .unwrap_or_default();
    assert_eq!(
        texts(&by_task),
        vec!["first question".to_owned(), "second question".to_owned()]
    );
}

async fn answer_first(repo: &dyn QuestionRepo, first: &Question, answer_at: OffsetDateTime) {
    let mut answered = first.clone();
    let answer = QuestionAnswer::new("done".into(), AnswerSource::Coordinator, answer_at);
    assert!(answer.is_ok());
    if let Ok(answer) = answer {
        assert!(answered.answer(answer, answer_at).is_ok());
    }
    assert!(repo.save(&answered).await.is_ok());
    let replaced = unwrap_ok(repo.get(first.id()).await).flatten();
    assert_eq!(
        replaced.as_ref().map(Question::status),
        Some(QuestionStatus::Answered)
    );
    assert_eq!(
        replaced.as_ref().map(Question::text),
        Some("first question")
    );
}

async fn assert_open_and_fingerprint(
    repo: &dyn QuestionRepo,
    project: ProjectId,
    first: &Question,
    answer_at: OffsetDateTime,
) {
    let t0 = OffsetDateTime::UNIX_EPOCH;
    let asker = AgentId::from_uuid(Uuid::from_u128(73));
    let open_only = unwrap_ok(repo.list_by_project(project, true, 10).await).unwrap_or_default();
    assert_eq!(
        texts(&open_only),
        vec!["third question".to_owned(), "second question".to_owned()]
    );
    let open_asker = unwrap_ok(repo.list_open_by_asker(asker).await).unwrap_or_default();
    assert_eq!(texts(&open_asker), vec!["second question".to_owned()]);
    let found = unwrap_ok(
        repo.find_answered_by_fingerprint(project, first.fingerprint(), t0)
            .await,
    )
    .flatten();
    assert_eq!(found.as_ref().map(Question::id), Some(first.id()));
    let too_new = unwrap_ok(
        repo.find_answered_by_fingerprint(
            project,
            first.fingerprint(),
            answer_at + Duration::seconds(1),
        )
        .await,
    )
    .flatten();
    assert!(too_new.is_none());
}

fn texts(rows: &[Question]) -> Vec<String> {
    rows.iter().map(|row| row.text().to_owned()).collect()
}

fn must_question(
    n: u128,
    project: ProjectId,
    task: Option<TaskId>,
    asker: AgentId,
    at: OffsetDateTime,
    text: &str,
) -> Option<Question> {
    unwrap_ok(Question::new(
        QuestionId::from_uuid(Uuid::from_u128(90 + n)),
        kas_domain::NewQuestion {
            project,
            task,
            asker,
            text: text.into(),
            context: None,
            blocking: false,
        },
        at,
    ))
}

#[cfg(test)]
mod fake_suite {
    use super::run;
    use crate::testing::repos::{FakeQuestionRepo, InMemoryProjectRepo};

    #[tokio::test]
    async fn fake_question_repo_suite() {
        run(&InMemoryProjectRepo::new(), &FakeQuestionRepo::new()).await;
    }
}
