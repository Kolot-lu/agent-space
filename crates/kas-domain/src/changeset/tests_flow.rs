//! Item transitions and serde of a changeset.

use super::test_helpers::{
    changeset, id, import_secrets, model, policy, project, role, rule_input,
};
use super::{ChangeAuthor, ChangeKind, Changeset, ItemStatus, UndoData};
use crate::{AgentId, AutonomyMode, AutonomyPolicy, DomainError, MemoryRecordId, SecretId};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

#[test]
fn legal_and_illegal_mark_transitions() {
    let current = AutonomyPolicy::new_default();
    let mut sheet = changeset(
        vec![
            ChangeKind::StartIndexing,
            ChangeKind::StartIndexing,
            ChangeKind::StartIndexing,
        ],
        &current,
    );
    let later = OffsetDateTime::UNIX_EPOCH + Duration::seconds(1);

    mark_applied(&mut sheet, 0, None, later);
    assert_eq!(sheet.updated_at(), later);

    assert!(sheet.mark(1, ItemStatus::Rejected, None, later).is_ok());
    assert!(
        sheet
            .mark(
                2,
                ItemStatus::Failed {
                    error: "boom".into()
                },
                None,
                later
            )
            .is_ok()
    );
    assert!(sheet.mark(2, ItemStatus::Pending, None, later).is_ok());
    assert!(matches!(sheet.items()[2].status(), ItemStatus::Pending));

    let unknown = sheet.mark(9, ItemStatus::Applied, None, later);
    assert!(matches!(
        unknown,
        Err(DomainError::Invalid { field: "index", .. })
    ));

    let again = sheet.mark(0, ItemStatus::Applied, None, later);
    assert!(matches!(
        again,
        Err(DomainError::Invalid {
            field: "status",
            ..
        })
    ));
    let pending_undo = sheet.mark(2, ItemStatus::Undone, None, later);
    assert!(matches!(
        pending_undo,
        Err(DomainError::Invalid {
            field: "status",
            ..
        })
    ));
    let rejected_apply = sheet.mark(1, ItemStatus::Applied, None, later);
    assert!(matches!(
        rejected_apply,
        Err(DomainError::Invalid {
            field: "status",
            ..
        })
    ));
}

#[test]
fn applied_to_undone_requires_undo_data() {
    let current = AutonomyPolicy::new_default();
    let mut sheet = changeset(vec![ChangeKind::StartIndexing], &current);
    let later = OffsetDateTime::UNIX_EPOCH + Duration::seconds(1);
    mark_applied(&mut sheet, 0, None, later);
    let without = sheet.mark(0, ItemStatus::Undone, None, later);
    assert!(matches!(
        without,
        Err(DomainError::Invalid {
            field: "status",
            ..
        })
    ));

    let mut with_undo = changeset(
        vec![ChangeKind::SetAutonomy {
            policy: AutonomyPolicy::new_default(),
        }],
        &current,
    );
    let undo = UndoData::Autonomy {
        previous: current.clone(),
    };
    assert!(
        with_undo
            .mark(0, ItemStatus::Applied, Some(undo), later)
            .is_ok()
    );
    assert!(with_undo.mark(0, ItemStatus::Undone, None, later).is_ok());
    assert!(matches!(with_undo.items()[0].status(), ItemStatus::Undone));
    assert!(!with_undo.open());
}

#[test]
fn serde_round_trip_covers_every_kind_and_undo() {
    let current = policy(AutonomyMode::Manual, 3, None, None);
    let mut sheet = Changeset::new(
        id(3),
        project(),
        ChangeAuthor::Agent {
            agent: AgentId::from_uuid(Uuid::from_u128(4)),
        },
        "all kinds".into(),
        vec![
            ChangeKind::SetRoleModel {
                role: role(),
                choice: Some(model()),
            },
            ChangeKind::ProposeRule {
                input: rule_input(),
            },
            ChangeKind::StartIndexing,
            import_secrets(),
            ChangeKind::SetAutonomy {
                policy: policy(AutonomyMode::Semi, 3, Some(100), Some(10)),
            },
        ],
        &current,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("changeset");
    let later = OffsetDateTime::UNIX_EPOCH + Duration::seconds(2);
    let undos = [
        UndoData::RoleModel {
            role: role(),
            previous: None,
        },
        UndoData::RetireRule {
            rule: MemoryRecordId::from_uuid(Uuid::from_u128(8)),
        },
        UndoData::DeleteSecrets {
            secrets: vec![SecretId::from_uuid(Uuid::from_u128(11))],
        },
        UndoData::Autonomy { previous: current },
    ];
    assert!(
        sheet
            .mark(0, ItemStatus::Applied, Some(undos[0].clone()), later)
            .is_ok()
    );
    assert!(
        sheet
            .mark(1, ItemStatus::Applied, Some(undos[1].clone()), later)
            .is_ok()
    );
    assert!(sheet.mark(2, ItemStatus::Applied, None, later).is_ok());
    assert!(
        sheet
            .mark(3, ItemStatus::Applied, Some(undos[2].clone()), later)
            .is_ok()
    );
    assert!(
        sheet
            .mark(4, ItemStatus::Applied, Some(undos[3].clone()), later)
            .is_ok()
    );

    let json = serde_json::to_string(&sheet).expect("encode");
    let back: Changeset = serde_json::from_str(&json).expect("decode");
    assert_eq!(back, sheet);
    assert_eq!(back.items().len(), 5);
    assert!(matches!(
        back.items()[0].undo(),
        Some(UndoData::RoleModel { .. })
    ));
    assert!(matches!(
        back.items()[1].undo(),
        Some(UndoData::RetireRule { .. })
    ));
    assert!(back.items()[2].undo().is_none());
    assert!(matches!(
        back.items()[3].undo(),
        Some(UndoData::DeleteSecrets { .. })
    ));
    assert!(matches!(
        back.items()[4].undo(),
        Some(UndoData::Autonomy { .. })
    ));
}

fn mark_applied(sheet: &mut Changeset, index: u16, undo: Option<UndoData>, at: OffsetDateTime) {
    assert!(sheet.mark(index, ItemStatus::Applied, undo, at).is_ok());
    assert!(matches!(
        sheet.items()[usize::from(index)].status(),
        ItemStatus::Applied
    ));
}
