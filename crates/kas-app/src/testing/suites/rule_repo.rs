//! Behaviour suite for [`RuleRepo`].

use crate::ports::{MemoryRepo, ProjectRepo, RuleBatchRow, RuleRepo};
use crate::testing::suites::helpers::{save_suite_project, unwrap_ok};
use kas_domain::{
    MemoryKind, MemoryRecord, MemoryRecordId, NewRecord, ProjectId, RoleName, RuleMeta, RuleScope,
    RuleSource, Sender,
};
use time::OffsetDateTime;
use uuid::Uuid;

/// Runs the generic [`RuleRepo`] checks against `repo`.
///
/// Creates parent projects and rule records first so SQLite foreign keys and
/// project joins succeed.
///
/// # Panics
/// Panics when an assertion fails (the port violated the contract).
pub async fn run(projects: &dyn ProjectRepo, memory: &dyn MemoryRepo, repo: &dyn RuleRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(41));
    let other = ProjectId::from_uuid(Uuid::from_u128(42));
    save_suite_project(projects, project, "RuleAlpha", "rule-suite").await;
    save_suite_project(projects, other, "RuleBeta", "rule-suite").await;

    let first_id = MemoryRecordId::from_uuid(Uuid::from_u128(51));
    let second_id = MemoryRecordId::from_uuid(Uuid::from_u128(52));
    let foreign_id = MemoryRecordId::from_uuid(Uuid::from_u128(53));
    save_rule(memory, first_id, project, "first").await;
    save_rule(memory, second_id, project, "second").await;
    save_rule(memory, foreign_id, other, "other").await;

    let missing = MemoryRecordId::from_uuid(Uuid::from_u128(90));
    assert!(matches!(repo.get(missing).await, Ok(None)));

    let first = meta(first_id, RuleScope::Project, None);
    let second = meta(second_id, RuleScope::Project, Some("why".into()));
    let foreign = meta(foreign_id, RuleScope::Project, None);
    let (Some(first), Some(second), Some(foreign)) = (first, second, foreign) else {
        return;
    };

    assert!(repo.save(&first).await.is_ok());
    assert!(repo.save(&second).await.is_ok());
    assert!(repo.save(&foreign).await.is_ok());

    let loaded = repo.get(first_id).await.ok().flatten();
    assert_eq!(loaded.as_ref().map(RuleMeta::record), Some(first_id));
    assert_eq!(
        loaded.as_ref().map(RuleMeta::scope),
        Some(&RuleScope::Project)
    );

    let Some(role) = unwrap_ok(RoleName::new("core")) else {
        return;
    };
    let mut updated = first.clone();
    updated.set_scope(RuleScope::Role(role.clone()));
    assert!(repo.save(&updated).await.is_ok());
    let loaded = repo.get(first_id).await.ok().flatten();
    assert_eq!(
        loaded.as_ref().map(RuleMeta::scope),
        Some(&RuleScope::Role(role))
    );

    let listed = repo.list(project).await.ok().unwrap_or_default();
    assert_eq!(listed.len(), 2);
    assert!(listed.iter().any(|item| item.record() == first_id));
    assert!(listed.iter().any(|item| item.record() == second_id));
    assert!(!listed.iter().any(|item| item.record() == foreign_id));

    let other_listed = repo.list(other).await.ok().unwrap_or_default();
    assert_eq!(other_listed.len(), 1);
    assert_eq!(other_listed[0].record(), foreign_id);

    check_batches(repo, project, other, [first_id, second_id, foreign_id]).await;
}

async fn check_batches(
    repo: &dyn RuleRepo,
    project: ProjectId,
    other: ProjectId,
    [first, second, foreign]: [MemoryRecordId; 3],
) {
    let row = |batch: &str, rule, project, approved, secs| RuleBatchRow {
        batch: batch.into(),
        project,
        rule,
        approved,
        at: OffsetDateTime::UNIX_EPOCH + time::Duration::seconds(secs),
        undone: false,
    };
    assert!(
        repo.last_batch(project)
            .await
            .is_ok_and(|rows| rows.is_empty())
    );
    let old = [row("old", first, project, true, 1)];
    let new = [
        row("new", first, project, false, 2),
        row("new", second, project, true, 2),
    ];
    assert!(repo.save_batch(&old).await.is_ok());
    assert!(repo.save_batch(&new).await.is_ok());
    assert!(
        repo.save_batch(&[row("foreign", foreign, other, true, 3)])
            .await
            .is_ok()
    );
    let last = repo.last_batch(project).await.ok().unwrap_or_default();
    assert_eq!(last.len(), 2);
    assert!(last.iter().all(|item| item.batch == "new" && !item.undone));
    assert_eq!(
        repo.batch(project, "old")
            .await
            .ok()
            .unwrap_or_default()
            .len(),
        1
    );
    assert!(
        repo.batch(other, "old")
            .await
            .is_ok_and(|rows| rows.is_empty())
    );
    assert!(repo.mark_batch_undone("new").await.is_ok());
    let last = repo.last_batch(project).await.ok().unwrap_or_default();
    assert!(last.iter().all(|item| item.undone));
}

async fn save_rule(memory: &dyn MemoryRepo, id: MemoryRecordId, project: ProjectId, title: &str) {
    let Some(record) = unwrap_ok(MemoryRecord::new(
        id,
        project,
        Sender::User,
        NewRecord {
            kind: MemoryKind::Rule,
            title: title.into(),
            body: "body".into(),
            tags: Vec::new(),
            links: Vec::new(),
        },
        OffsetDateTime::UNIX_EPOCH,
    )) else {
        return;
    };
    assert!(memory.save(&record).await.is_ok());
}

fn meta(id: MemoryRecordId, scope: RuleScope, reason: Option<String>) -> Option<RuleMeta> {
    unwrap_ok(RuleMeta::new(
        id,
        scope,
        RuleSource::User,
        reason,
        Sender::User,
        Vec::new(),
    ))
}
