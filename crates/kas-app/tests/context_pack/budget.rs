use super::support::{built_pack, create_task, pack_fx, spec_with_files};
use kas_app::{AppError, ProjectScope};
use kas_domain::{PackSectionKind, TaskId};
use uuid::Uuid;

#[tokio::test]
async fn pack_has_task_section_first_and_respects_budget() {
    let fx = pack_fx().await;
    let pack = built_pack(&fx, "pack briefing").await;
    assert_eq!(pack.sections[0].kind, PackSectionKind::Task);
    assert!(pack.tokens <= pack.budget);
    assert!(
        pack.notes
            .iter()
            .any(|note| note == "rules: not available yet")
    );
}

#[tokio::test]
async fn budget_is_defaulted_and_clamped() {
    let fx = pack_fx().await;
    let task = create_task(&fx, "pack briefing", spec_with_files(&[])).await;
    let defaulted = fx
        .context
        .build(ProjectScope::Owner, task.id(), None)
        .await
        .expect("default");
    assert_eq!(defaulted.budget, 4000);
    let low = fx
        .context
        .build(ProjectScope::Owner, task.id(), Some(10))
        .await
        .expect("low");
    assert_eq!(low.budget, 500);
    let high = fx
        .context
        .build(ProjectScope::Owner, task.id(), Some(1_000_000))
        .await
        .expect("high");
    assert_eq!(high.budget, 32000);
}

#[tokio::test]
async fn missing_task_is_not_found() {
    let fx = pack_fx().await;
    let missing = TaskId::from_uuid(Uuid::from_u128(999));
    let err = fx
        .context
        .build(ProjectScope::Owner, missing, None)
        .await
        .expect_err("missing task");
    assert!(matches!(err, AppError::NotFound { entity: "task", .. }));
}
