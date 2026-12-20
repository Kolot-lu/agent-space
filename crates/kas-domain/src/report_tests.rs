use super::*;
use crate::FeedEntryId;
use uuid::Uuid;

fn ids() -> (ProjectId, AgentId, TaskId, ReportId) {
    (
        ProjectId::from_uuid(Uuid::from_u128(1)),
        AgentId::from_uuid(Uuid::from_u128(2)),
        TaskId::from_uuid(Uuid::from_u128(3)),
        ReportId::from_uuid(Uuid::from_u128(4)),
    )
}

fn sample(outcome: ReportOutcome, blockers: Option<&str>, task: Option<TaskId>) -> NewReport {
    let (project, agent, default_task, _) = ids();
    NewReport {
        project,
        agent,
        task: task.or(Some(default_task)),
        outcome,
        summary: "  done  ".into(),
        files_changed: vec!["README.md".into()],
        learnings: vec!["trim summaries".into()],
        blockers: blockers.map(str::to_owned),
    }
}

#[test]
fn summary_is_trimmed_and_bounded() {
    let (_, _, _, id) = ids();
    let report = Report::new(
        sample(ReportOutcome::Completed, None, None),
        id,
        OffsetDateTime::UNIX_EPOCH,
    )
    .unwrap();
    assert_eq!(report.summary(), "done");
    let mut empty = sample(ReportOutcome::Completed, None, None);
    empty.summary = "   ".into();
    assert!(empty.validate().is_err());
    assert!(Report::new(empty.clone(), id, OffsetDateTime::UNIX_EPOCH).is_err());
    let mut long = sample(ReportOutcome::Completed, None, None);
    long.summary = "a".repeat(8001);
    assert!(Report::new(long, id, OffsetDateTime::UNIX_EPOCH).is_err());
}

#[test]
fn blockers_match_blocked_outcome() {
    let (_, _, _, id) = ids();
    assert!(
        Report::new(
            sample(ReportOutcome::Blocked, Some("waiting"), None),
            id,
            OffsetDateTime::UNIX_EPOCH
        )
        .is_ok()
    );
    assert!(
        Report::new(
            sample(ReportOutcome::Blocked, None, None),
            id,
            OffsetDateTime::UNIX_EPOCH
        )
        .is_err()
    );
    assert!(
        Report::new(
            sample(ReportOutcome::Completed, Some("nope"), None),
            id,
            OffsetDateTime::UNIX_EPOCH
        )
        .is_err()
    );
}

#[test]
fn list_caps_are_enforced() {
    let (_, _, _, id) = ids();
    let mut files = sample(ReportOutcome::Completed, None, None);
    files.files_changed = vec!["f".into(); 201];
    assert!(Report::new(files, id, OffsetDateTime::UNIX_EPOCH).is_err());
    let mut learnings = sample(ReportOutcome::Completed, None, None);
    learnings.learnings = vec!["l".into(); 21];
    assert!(Report::new(learnings, id, OffsetDateTime::UNIX_EPOCH).is_err());
    let mut long_file = sample(ReportOutcome::Completed, None, None);
    long_file.files_changed = vec!["x".repeat(301)];
    assert!(Report::new(long_file, id, OffsetDateTime::UNIX_EPOCH).is_err());
}

#[test]
fn feed_text_bounds() {
    let (project, agent, _, report) = ids();
    let id = FeedEntryId::from_uuid(Uuid::from_u128(5));
    assert!(
        FeedEntry::new(
            id,
            project,
            OffsetDateTime::UNIX_EPOCH,
            FeedKind::Status,
            Some(agent),
            "ok"
        )
        .is_ok()
    );
    assert!(
        FeedEntry::new(
            id,
            project,
            OffsetDateTime::UNIX_EPOCH,
            FeedKind::Report { report },
            Some(agent),
            ""
        )
        .is_err()
    );
    let too_long = "x".repeat(501);
    assert!(
        FeedEntry::new(
            id,
            project,
            OffsetDateTime::UNIX_EPOCH,
            FeedKind::Autonomy,
            None,
            &too_long
        )
        .is_err()
    );
}
