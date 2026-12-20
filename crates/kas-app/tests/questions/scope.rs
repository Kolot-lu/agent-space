//! Foreign question ids look missing; answer sources must stay in the question's project.

use super::support::{filed_id, fx};
use kas_app::ProjectScope;
use kas_app::testing::save_named_agent;
use kas_domain::{
    AgentKind, AnswerSource, MemoryKind, NewRecord, QuestionId, QuestionStatus, Sender,
};
use uuid::Uuid;

#[path = "../support/same_missing.rs"]
mod same_missing;
use same_missing::{hide_pair, other_project};

#[tokio::test]
async fn question_methods_hide_foreign_ids_as_missing() {
    let fx = fx().await;
    let (_git, other) = other_project(&fx.deps, "OtherAsk").await;
    let foreign_worker =
        save_named_agent(&fx.deps, other.id(), "outsider", AgentKind::Worker).await;
    let _ = save_named_agent(&fx.deps, other.id(), "olead", AgentKind::Coordinator).await;
    let foreign = filed_id(
        fx.service
            .ask(foreign_worker, "Secret?".into(), None, false)
            .await
            .expect("ask"),
    );
    let missing = QuestionId::from_uuid(Uuid::from_u128(0x99));
    let scope = ProjectScope::Project(fx.project);
    hide_pair(
        &fx.service.get(scope, foreign).await.unwrap_err(),
        &fx.service.get(scope, missing).await.unwrap_err(),
        foreign,
        missing,
    );
    hide_pair(
        &fx.service.escalate(scope, foreign, None).await.unwrap_err(),
        &fx.service.escalate(scope, missing, None).await.unwrap_err(),
        foreign,
        missing,
    );
    hide_pair(
        &fx.service.cancel(scope, foreign).await.unwrap_err(),
        &fx.service.cancel(scope, missing).await.unwrap_err(),
        foreign,
        missing,
    );
    hide_pair(
        &fx.service
            .answer(scope, foreign, "no".into(), AnswerSource::Coordinator, None)
            .await
            .unwrap_err(),
        &fx.service
            .answer(scope, missing, "no".into(), AnswerSource::Coordinator, None)
            .await
            .unwrap_err(),
        foreign,
        missing,
    );
    let stored = fx
        .service
        .get(ProjectScope::Owner, foreign)
        .await
        .expect("owner");
    assert_eq!(stored.status(), QuestionStatus::Open);
}

#[tokio::test]
async fn answer_rejects_foreign_record_and_from_agent() {
    let fx = fx().await;
    let id = filed_id(
        fx.service
            .ask(fx.worker, "Own?".into(), None, false)
            .await
            .expect("ask"),
    );
    let (_git, other) = other_project(&fx.deps, "OtherCite").await;
    let foreign_agent = save_named_agent(&fx.deps, other.id(), "relay", AgentKind::Worker).await;
    let foreign_record = fx
        .memory
        .remember(
            other.id(),
            Sender::User,
            NewRecord {
                kind: MemoryKind::Fact,
                title: "Other".into(),
                body: "foreign fact".into(),
                tags: Vec::new(),
                links: Vec::new(),
            },
        )
        .await
        .expect("record");
    let missing_record = kas_domain::MemoryRecordId::from_uuid(Uuid::from_u128(0x98));
    hide_pair(
        &fx.service
            .answer(
                ProjectScope::Project(fx.project),
                id,
                "cite".into(),
                AnswerSource::Memory {
                    record: foreign_record.id(),
                },
                None,
            )
            .await
            .unwrap_err(),
        &fx.service
            .answer(
                ProjectScope::Project(fx.project),
                id,
                "cite".into(),
                AnswerSource::Memory {
                    record: missing_record,
                },
                None,
            )
            .await
            .unwrap_err(),
        foreign_record.id(),
        missing_record,
    );
    let missing_agent = kas_domain::AgentId::from_uuid(Uuid::from_u128(0x97));
    hide_pair(
        &fx.service
            .answer(
                ProjectScope::Project(fx.project),
                id,
                "relay".into(),
                AnswerSource::Agent { id: foreign_agent },
                None,
            )
            .await
            .unwrap_err(),
        &fx.service
            .answer(
                ProjectScope::Project(fx.project),
                id,
                "relay".into(),
                AnswerSource::Agent { id: missing_agent },
                None,
            )
            .await
            .unwrap_err(),
        foreign_agent,
        missing_agent,
    );
    let stored = fx
        .service
        .get(ProjectScope::Owner, id)
        .await
        .expect("still open");
    assert_eq!(stored.status(), QuestionStatus::Open);
}
