//! Plan node upsert refuses a repo or decision from another project.

use super::{fixture, input, upsert};
use kas_domain::{MemoryKind, MemoryRecord, MemoryRecordId, NewRecord, PlanNodeKind, Sender};
use time::OffsetDateTime;
use uuid::Uuid;

#[path = "../support/same_missing.rs"]
mod same_missing;
use same_missing::{hide_pair, other_project};

#[tokio::test]
async fn upsert_hides_foreign_repo_and_decision_as_missing() {
    let fx = fixture("plan-scope").await;
    let product = upsert(&fx, PlanNodeKind::Product, None, "Product").await;
    let (_git, other) = other_project(&fx.deps, "OtherPlan").await;
    let foreign_repo = other.repos().first().expect("repo").id();
    let missing_repo = kas_domain::RepoId::from_uuid(Uuid::from_u128(0x99));
    let mut with_repo = input(PlanNodeKind::Area, Some(product.id()), "Core");
    with_repo.repo = Some(foreign_repo);
    let mut missing_input = input(PlanNodeKind::Area, Some(product.id()), "Core");
    missing_input.repo = Some(missing_repo);
    hide_pair(
        &fx.service
            .upsert_node(fx.project, None, with_repo)
            .await
            .unwrap_err(),
        &fx.service
            .upsert_node(fx.project, None, missing_input)
            .await
            .unwrap_err(),
        foreign_repo,
        missing_repo,
    );

    let foreign_record = MemoryRecord::new(
        MemoryRecordId::from_uuid(fx.deps.ids.next_uuid()),
        other.id(),
        Sender::User,
        NewRecord {
            kind: MemoryKind::Decision,
            title: "PlanScopeAway".into(),
            body: "decision from the other plan".into(),
            tags: Vec::new(),
            links: Vec::new(),
        },
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("record");
    fx.records.save(&foreign_record).await.expect("save");
    let missing_record = MemoryRecordId::from_uuid(Uuid::from_u128(0x98));
    let mut with_decision = input(PlanNodeKind::Area, Some(product.id()), "Decide");
    with_decision.decisions = vec![foreign_record.id()];
    let mut missing_decision = input(PlanNodeKind::Area, Some(product.id()), "Decide");
    missing_decision.decisions = vec![missing_record];
    hide_pair(
        &fx.service
            .upsert_node(fx.project, None, with_decision)
            .await
            .unwrap_err(),
        &fx.service
            .upsert_node(fx.project, None, missing_decision)
            .await
            .unwrap_err(),
        foreign_record.id(),
        missing_record,
    );
    let nodes = fx.service.overview(fx.project, None).await.expect("plan");
    assert!(nodes.nodes.iter().all(|view| view.node.title() != "Core"));
}
