//! Domain tests for merge-queue steps, checks and entries.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::{
    MergeCheck, MergeEntry, MergeFailure, MergeStep, NewMergeEntry, validate_merge_checks,
};
use crate::{CommandId, DomainError, MergeEntryId, ProjectId, RepoId, TaskId};
use time::OffsetDateTime;
use uuid::Uuid;

fn now() -> OffsetDateTime {
    OffsetDateTime::UNIX_EPOCH
}

fn entry() -> MergeEntry {
    MergeEntry::new(NewMergeEntry {
        id: MergeEntryId::from_uuid(Uuid::from_u128(1)),
        project: ProjectId::from_uuid(Uuid::from_u128(2)),
        task: TaskId::from_uuid(Uuid::from_u128(3)),
        repo: RepoId::from_uuid(Uuid::from_u128(4)),
        repo_name: "app".into(),
        branch: "kas/p/worker".into(),
        target: "main".into(),
        now: now(),
    })
    .expect("entry")
}

fn checking() -> MergeStep {
    MergeStep::Checking {
        done: 0,
        total: 1,
        run: None,
    }
}

fn fail() -> MergeFailure {
    MergeFailure::Error {
        message: "boom".into(),
    }
}

#[test]
fn allowed_happy_path() {
    let mut item = entry();
    item.advance_to(MergeStep::Updating, now()).unwrap();
    item.advance_to(checking(), now()).unwrap();
    item.advance_to(
        MergeStep::Checking {
            done: 1,
            total: 1,
            run: Some(CommandId::from_uuid(Uuid::from_u128(9))),
        },
        now(),
    )
    .unwrap();
    item.advance_to(MergeStep::Advancing, now()).unwrap();
    item.advance_to(
        MergeStep::Merged {
            commit: Some("abc".into()),
        },
        now(),
    )
    .unwrap();
    assert!(!item.is_active());
}

#[test]
fn nothing_to_merge_from_updating() {
    let mut item = entry();
    item.advance_to(MergeStep::Updating, now()).unwrap();
    item.advance_to(MergeStep::Merged { commit: None }, now())
        .unwrap();
}

#[test]
fn active_steps_can_stop() {
    for start in [
        MergeStep::Queued,
        MergeStep::Updating,
        checking(),
        MergeStep::Advancing,
    ] {
        for stop in [
            MergeStep::SentBack { reason: fail() },
            MergeStep::Blocked { reason: fail() },
            MergeStep::Cancelled,
        ] {
            let mut item = entry();
            walk_to(&mut item, &start);
            item.advance_to(stop, now()).expect("stop");
        }
    }
}

#[test]
fn restart_and_retry_requeue() {
    for start in [MergeStep::Updating, checking(), MergeStep::Advancing] {
        let mut item = entry();
        walk_to(&mut item, &start);
        item.advance_to(MergeStep::Queued, now()).unwrap();
        assert!(item.is_active());
    }
    let mut blocked = entry();
    blocked
        .advance_to(MergeStep::Blocked { reason: fail() }, now())
        .unwrap();
    blocked.advance_to(MergeStep::Queued, now()).unwrap();
    blocked
        .advance_to(MergeStep::Blocked { reason: fail() }, now())
        .unwrap();
    blocked.advance_to(MergeStep::Cancelled, now()).unwrap();
}

#[test]
fn forbidden_transitions() {
    let mut item = entry();
    let err = item.advance_to(MergeStep::Advancing, now()).unwrap_err();
    assert!(matches!(
        err,
        DomainError::InvalidTransition {
            machine: "merge",
            ..
        }
    ));
    item.advance_to(MergeStep::Updating, now()).unwrap();
    assert!(item.advance_to(MergeStep::Advancing, now()).is_err());
    item.advance_to(checking(), now()).unwrap();
    item.advance_to(MergeStep::Advancing, now()).unwrap();
    item.advance_to(MergeStep::Merged { commit: None }, now())
        .unwrap();
    assert!(item.advance_to(MergeStep::Queued, now()).is_err());
    assert!(item.advance_to(MergeStep::Cancelled, now()).is_err());
}

#[test]
fn merge_check_validation() {
    assert!(MergeCheck::new("test".into(), vec!["cargo".into(), "test".into()]).is_ok());
    assert!(MergeCheck::new(String::new(), vec!["true".into()]).is_err());
    assert!(MergeCheck::new("x".repeat(41), vec!["true".into()]).is_err());
    assert!(MergeCheck::new("ok".into(), Vec::new()).is_err());
    assert!(MergeCheck::new("ok".into(), vec![String::new()]).is_err());
    let many: Vec<String> = (0..33).map(|n| n.to_string()).collect();
    assert!(MergeCheck::new("ok".into(), many).is_err());
}

#[test]
fn check_list_unique_and_capped() {
    let a = MergeCheck::new("a".into(), vec!["true".into()]).unwrap();
    let b = MergeCheck::new("a".into(), vec!["false".into()]).unwrap();
    assert!(validate_merge_checks(&[a.clone(), b]).is_err());
    let checks: Vec<MergeCheck> = (0..11)
        .map(|n| MergeCheck::new(format!("c{n}"), vec!["true".into()]).unwrap())
        .collect();
    assert!(validate_merge_checks(&checks).is_err());
    assert!(validate_merge_checks(&[a]).is_ok());
}

fn walk_to(item: &mut MergeEntry, target: &MergeStep) {
    match target {
        MergeStep::Queued
        | MergeStep::Merged { .. }
        | MergeStep::SentBack { .. }
        | MergeStep::Blocked { .. }
        | MergeStep::Cancelled => {}
        MergeStep::Updating => item.advance_to(MergeStep::Updating, now()).unwrap(),
        MergeStep::Checking { .. } => {
            item.advance_to(MergeStep::Updating, now()).unwrap();
            item.advance_to(checking(), now()).unwrap();
        }
        MergeStep::Advancing => {
            item.advance_to(MergeStep::Updating, now()).unwrap();
            item.advance_to(checking(), now()).unwrap();
            item.advance_to(MergeStep::Advancing, now()).unwrap();
        }
    }
}
