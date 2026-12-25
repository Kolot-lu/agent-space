//! Memory record validation and supersede transitions.

use kas_domain::{
    DomainError, MemoryKind, MemoryRecord, MemoryRecordId, NewRecord, ProjectId, RecordLink,
    RecordStatus, Sender,
};
use time::OffsetDateTime;
use uuid::Uuid;

fn ids() -> (MemoryRecordId, ProjectId) {
    (
        MemoryRecordId::from_uuid(Uuid::from_u128(1)),
        ProjectId::from_uuid(Uuid::from_u128(2)),
    )
}

fn input(kind: MemoryKind, title: &str, body: &str) -> NewRecord {
    NewRecord {
        kind,
        title: title.into(),
        body: body.into(),
        tags: vec!["core".into()],
        links: vec![RecordLink::Path("crates/kas-domain".into())],
    }
}

fn create(kind: MemoryKind, title: &str, body: &str) -> Result<MemoryRecord, DomainError> {
    let (id, project) = ids();
    MemoryRecord::new(
        id,
        project,
        Sender::User,
        input(kind, title, body),
        OffsetDateTime::UNIX_EPOCH,
    )
}

#[test]
fn memory_record_validation_table() {
    assert!(create(MemoryKind::Fact, " Title ", "body").is_ok());
    assert_eq!(
        create(MemoryKind::Fact, " Title ", "body")
            .map(|record| record.title().to_owned())
            .ok()
            .as_deref(),
        Some("Title")
    );
    assert!(create(MemoryKind::Fact, "", "body").is_err());
    assert!(create(MemoryKind::Fact, "   ", "body").is_err());
    assert!(create(MemoryKind::Fact, &"t".repeat(120), "body").is_ok());
    assert!(create(MemoryKind::Fact, &"t".repeat(121), "body").is_err());
    assert!(create(MemoryKind::Fact, "ok", "").is_err());
    assert!(create(MemoryKind::Fact, "ok", &"b".repeat(4000)).is_ok());
    assert!(create(MemoryKind::Fact, "ok", &"b".repeat(4001)).is_err());

    let (id, project) = ids();
    let mut bad_tag = input(MemoryKind::Fact, "ok", "body");
    bad_tag.tags = vec!["Not Valid".into()];
    assert!(
        MemoryRecord::new(
            id,
            project,
            Sender::User,
            bad_tag,
            OffsetDateTime::UNIX_EPOCH
        )
        .is_err()
    );

    let mut dotted = input(MemoryKind::Fact, "ok", "body");
    dotted.links = vec![RecordLink::Path("crates/../secret".into())];
    assert!(
        MemoryRecord::new(
            id,
            project,
            Sender::User,
            dotted,
            OffsetDateTime::UNIX_EPOCH
        )
        .is_err()
    );
}

#[test]
fn successor_and_supersede_transitions() {
    let first = create(MemoryKind::Decision, "Use RRF", "body");
    assert!(first.is_ok());
    let Ok(first) = first else {
        return;
    };
    let next_id = MemoryRecordId::from_uuid(Uuid::from_u128(3));
    let next = first.successor(
        next_id,
        "updated".into(),
        Sender::System,
        OffsetDateTime::UNIX_EPOCH,
    );
    assert!(next.is_ok());
    let Ok(next) = next else {
        return;
    };
    assert_eq!(next.supersedes(), Some(first.id()));
    assert_eq!(next.kind(), first.kind());
    assert_eq!(next.title(), first.title());
    assert_eq!(next.tags(), first.tags());
    assert_eq!(next.links(), first.links());

    let mut old = first;
    assert!(old.mark_superseded(next_id).is_ok());
    assert_eq!(old.status(), RecordStatus::Superseded);
    assert_eq!(old.superseded_by(), Some(next_id));
    assert!(!old.is_live());
    let err = old.mark_superseded(next_id);
    assert_eq!(
        err,
        Err(DomainError::InvalidTransition {
            machine: "memory_record",
            from: "superseded",
            command: "mark_superseded",
        })
    );
}

#[test]
fn rule_starts_proposed() {
    let rule = create(MemoryKind::Rule, "No unwrap", "body");
    assert!(rule.is_ok());
    let Ok(rule) = rule else {
        return;
    };
    assert_eq!(rule.status(), RecordStatus::Proposed);
    assert!(!rule.is_live());
    let fact = create(MemoryKind::Fact, "Fact", "body");
    assert!(fact.is_ok());
    let Ok(fact) = fact else {
        return;
    };
    assert_eq!(fact.status(), RecordStatus::Active);
    assert!(fact.is_live());
}

#[test]
fn retire_transitions() {
    let mut fact = create(MemoryKind::Fact, "Fact", "body").expect("fact");
    assert!(fact.retire().is_ok());
    assert_eq!(fact.status(), RecordStatus::Retired);
    assert!(!fact.is_live());
    assert_eq!(
        fact.retire(),
        Err(DomainError::InvalidTransition {
            machine: "memory_record",
            from: "retired",
            command: "retire",
        })
    );

    let mut rule = create(MemoryKind::Rule, "No unwrap", "body").expect("rule");
    assert!(rule.retire().is_ok());
    assert_eq!(rule.status(), RecordStatus::Retired);

    let mut superseded = create(MemoryKind::Decision, "Use RRF", "body").expect("decision");
    let next_id = MemoryRecordId::from_uuid(Uuid::from_u128(3));
    superseded.mark_superseded(next_id).expect("supersede");
    assert_eq!(
        superseded.retire(),
        Err(DomainError::InvalidTransition {
            machine: "memory_record",
            from: "superseded",
            command: "retire",
        })
    );
}

#[test]
fn reopen_puts_a_retired_rule_back_to_proposed() {
    let mut rule = create(MemoryKind::Rule, "No unwrap", "body").expect("rule");
    assert_eq!(
        rule.reopen(),
        Err(DomainError::InvalidTransition {
            machine: "memory_record",
            from: "proposed",
            command: "reopen",
        })
    );
    rule.activate().expect("activate");
    rule.retire().expect("retire");
    rule.reopen().expect("reopen");
    assert_eq!(rule.status(), RecordStatus::Proposed);
    rule.activate().expect("activate again");
    assert!(rule.is_live());

    let mut fact = create(MemoryKind::Fact, "Fact", "body").expect("fact");
    fact.retire().expect("retire");
    assert!(matches!(
        fact.reopen(),
        Err(DomainError::Invalid { field: "kind", .. })
    ));
}
