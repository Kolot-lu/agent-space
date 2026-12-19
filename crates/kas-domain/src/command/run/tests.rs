use super::*;
use crate::command::{
    CommandClass, CommandId, CommandOrigin, CommandProgress, CommandStep, WaitMode,
};
use crate::test_support::abs_path;
use crate::{DomainError, ProjectId};
use std::path::PathBuf;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

fn ids() -> (CommandId, ProjectId) {
    (
        CommandId::from_uuid(Uuid::from_u128(1)),
        ProjectId::from_uuid(Uuid::from_u128(2)),
    )
}

fn sample(now: OffsetDateTime) -> CommandRun {
    let (id, project) = ids();
    CommandRun::new(
        id,
        project,
        None,
        CommandOrigin::RunCommand,
        vec!["cargo".into(), "test".into()],
        abs_path("kas-cmd-run"),
        CommandClass::Test,
        WaitMode::Notify,
        now,
    )
    .unwrap()
}

#[test]
fn rejects_empty_argv_and_relative_cwd() {
    let (id, project) = ids();
    let now = OffsetDateTime::UNIX_EPOCH;
    let err = CommandRun::new(
        id,
        project,
        None,
        CommandOrigin::RunCommand,
        Vec::new(),
        abs_path("ok"),
        CommandClass::Other,
        WaitMode::Detached,
        now,
    )
    .unwrap_err();
    assert_eq!(
        err,
        DomainError::Invalid {
            field: "argv",
            reason: "must not be empty",
        }
    );
    let err = CommandRun::new(
        id,
        project,
        None,
        CommandOrigin::RunCommand,
        vec!["echo".into()],
        PathBuf::from("relative"),
        CommandClass::Other,
        WaitMode::Detached,
        now,
    )
    .unwrap_err();
    assert_eq!(
        err,
        DomainError::Invalid {
            field: "cwd",
            reason: "must be an absolute path",
        }
    );
}

#[test]
fn apply_sets_timestamps() {
    let start = OffsetDateTime::UNIX_EPOCH;
    let mut run = sample(start);
    assert!(run.started_at().is_none());
    assert!(run.finished_at().is_none());
    let t1 = start + Duration::seconds(1);
    run.apply(CommandStep::Start { pid: Some(9) }, t1).unwrap();
    assert_eq!(run.started_at(), Some(t1));
    assert!(run.finished_at().is_none());
    let t2 = start + Duration::seconds(5);
    run.apply(CommandStep::Exit { code: 0 }, t2).unwrap();
    assert_eq!(run.finished_at(), Some(t2));
}

#[test]
fn record_rss_keeps_peak() {
    let mut run = sample(OffsetDateTime::UNIX_EPOCH);
    run.record_rss(100);
    run.record_rss(50);
    run.record_rss(200);
    assert_eq!(run.peak_rss_bytes(), Some(200));
}

#[test]
fn set_progress_stores_value() {
    let mut run = sample(OffsetDateTime::UNIX_EPOCH);
    run.set_progress(CommandProgress::Tests {
        passed: 1,
        failed: 0,
        skipped: 0,
        total: Some(2),
    });
    assert_eq!(
        run.progress(),
        Some(&CommandProgress::Tests {
            passed: 1,
            failed: 0,
            skipped: 0,
            total: Some(2),
        })
    );
}
