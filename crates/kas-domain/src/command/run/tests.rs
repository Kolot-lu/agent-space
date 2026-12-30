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

#[test]
fn context_is_kept_and_an_old_entry_without_it_still_reads() {
    let task = crate::TaskId::from_uuid(Uuid::from_u128(9));
    let mut run = sample(OffsetDateTime::UNIX_EPOCH);
    run.set_context(
        Some(task),
        Some("core-2".into()),
        Some("Full check of the Providers page"),
    );

    assert_eq!(run.task(), Some(task));
    assert_eq!(run.agent_name(), Some("core-2"));
    assert_eq!(run.description(), Some("Full check of the Providers page"));
    let back: CommandRun = serde_json::from_str(&serde_json::to_string(&run).unwrap()).unwrap();
    assert_eq!(back, run);

    let mut old = serde_json::to_value(&run).unwrap();
    old.as_object_mut().unwrap().remove("context");
    let read: CommandRun = serde_json::from_value(old).unwrap();
    assert_eq!(read.task(), None);
    assert_eq!(read.agent_name(), None);
    assert_eq!(read.description(), None);
}

#[test]
fn a_description_is_one_short_line_and_blank_is_dropped() {
    let mut run = sample(OffsetDateTime::UNIX_EPOCH);

    run.set_context(None, None, Some("  first\nsecond \t third  "));
    assert_eq!(run.description(), Some("first second third"));

    run.set_context(None, None, Some(&"é".repeat(200)));
    let text = run.description().unwrap();
    assert_eq!(text.chars().count(), MAX_DESCRIPTION_CHARS);
    assert!(text.ends_with('…'));

    run.set_context(None, None, Some("  \n "));
    assert_eq!(run.description(), None);
}
