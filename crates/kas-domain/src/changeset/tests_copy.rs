//! Copy-attachment classification, target checks and serde.

use super::test_helpers::{id, policy, project};
use super::{ChangeAuthor, ChangeClass, ChangeKind, Changeset};
use crate::{AttachmentId, AutonomyMode, DomainError, RepoId};
use std::path::PathBuf;
use time::OffsetDateTime;
use uuid::Uuid;

#[test]
fn copy_attachment_class_follows_overwrite_and_hidden_folder() {
    let current = policy(AutonomyMode::Semi, 3, Some(1_000), Some(30));
    assert_eq!(
        copy_kind("design/assets", false).class(&current),
        ChangeClass::Safe
    );
    assert_eq!(
        copy_kind("design/assets", true).class(&current),
        ChangeClass::Sensitive
    );
    assert_eq!(
        copy_kind(".github/hooks", false).class(&current),
        ChangeClass::Sensitive
    );
}

#[test]
fn copy_attachment_refuses_bad_targets() {
    let current = policy(AutonomyMode::Manual, 3, None, None);
    for target in ["../x", "/x", r"C:\x", "", ".git", "vendor/.GIT/config"] {
        let err = Changeset::new(
            id(1),
            project(),
            ChangeAuthor::User,
            "copy".into(),
            vec![copy_kind(target, false)],
            &current,
            OffsetDateTime::UNIX_EPOCH,
        )
        .expect_err(target);
        assert!(
            matches!(
                err,
                DomainError::Invalid {
                    field: "target",
                    ..
                }
            ),
            "{target}: {err}"
        );
    }
}

#[test]
fn copy_attachment_serde_round_trip() {
    let kind = copy_kind("design/assets", false);
    let json = serde_json::to_value(&kind).expect("encode");
    assert_eq!(json["type"], "copy_attachment");
    let back: ChangeKind = serde_json::from_value(json).expect("decode");
    assert_eq!(back, kind);
}

fn copy_kind(target: &str, overwrite: bool) -> ChangeKind {
    ChangeKind::CopyAttachment {
        attachment: AttachmentId::from_uuid(Uuid::from_u128(4)),
        name: "pack.zip".into(),
        repo: RepoId::from_uuid(Uuid::from_u128(7)),
        target: PathBuf::from(target),
        overwrite,
    }
}
