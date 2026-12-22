use super::*;
use kas_app::{RunLogLine, RunLogStore, RunLogWriter, TRUNCATED_MIDDLE_MARKER};
use kas_domain::test_support::abs_path;
use kas_domain::{CommandClass, CommandId, CommandOrigin, ProjectId, WaitMode};
use uuid::Uuid;

fn sample_run(project: ProjectId, id: u128) -> CommandRun {
    CommandRun::new(
        CommandId::from_uuid(Uuid::from_u128(id)),
        project,
        None,
        CommandOrigin::RunCommand,
        vec!["echo".into()],
        abs_path("kas-run-log"),
        CommandClass::Other,
        WaitMode::Detached,
        OffsetDateTime::UNIX_EPOCH,
    )
    .unwrap()
}

fn write_all(store: &FileRunLogStore, run: &CommandRun, lines: impl IntoIterator<Item = String>) {
    let mut writer: Box<dyn RunLogWriter> = store.open(run).unwrap();
    for line in lines {
        writer.write_line(line).unwrap();
    }
    writer.finish().unwrap();
}

#[test]
fn open_write_search_and_truncate_marker() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileRunLogStore::with_caps(dir.path(), 200, 80);
    let project = ProjectId::from_uuid(Uuid::from_u128(9));
    let run = sample_run(project, 1);
    write_all(
        &store,
        &run,
        (0..40).map(|n| format!("out-{n:02} token-{n}")),
    );
    let size = store.size(&run).unwrap();
    assert!(size.truncated_middle, "{size:?}");
    assert_ne!(size.dropped_lines, 0);
    let read = store.read(&run, 1, 10).unwrap();
    assert!(
        read.iter()
            .any(|l| l.text.starts_with(TRUNCATED_MIDDLE_MARKER)),
        "{read:?}"
    );
    let hits = store.search(&run, "token-39", 5, 0).unwrap();
    assert!(hits.iter().any(|l| l.text.contains("token-39")), "{hits:?}");
    assert_eq!(size.lines, 40);
}

#[test]
fn rolled_log_keeps_logical_line_numbers() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileRunLogStore::with_caps(dir.path(), 400, 160);
    let run = sample_run(ProjectId::from_uuid(Uuid::from_u128(11)), 2);
    let total = 80_u64;
    write_all(
        &store,
        &run,
        (1..=total).map(|i| format!("line-{i:02} unique-{i}")),
    );
    let size = store.size(&run).unwrap();
    assert!(size.truncated_middle, "{size:?}");
    assert!(
        size.dropped_lines > 20,
        "expected at least two rolls: {size:?}"
    );
    assert_eq!(size.lines, total, "{size:?}");
    let from = size.lines.saturating_sub(4);
    let page = store.read(&run, from, 5).unwrap();
    let content: Vec<_> = page.iter().filter(|l| l.number > 0).collect();
    assert_eq!(content.len(), 5, "{page:?}");
    for (offset, line) in content.iter().enumerate() {
        let n = from + offset as u64;
        assert_eq!(line.number, n, "{page:?}");
        assert!(line.text.contains(&format!("unique-{n}")), "{page:?}");
    }
    let hits = store.search(&run, "unique-80", 1, 0).unwrap();
    let hit = hits
        .iter()
        .find(|l| l.text.contains("unique-80"))
        .unwrap_or_else(|| panic!("{hits:?}"));
    assert_eq!(hit.number, 80, "{hits:?}");
    let tail_from = size.lines.saturating_sub(39).saturating_add(1).max(1);
    let tail = store.read(&run, tail_from, 40).unwrap();
    assert!(
        tail.iter().any(|l| l.number > 0),
        "command_output tail empty: {tail:?}"
    );
}

#[test]
fn prune_drops_over_cap() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileRunLogStore::new(dir.path());
    let project = ProjectId::from_uuid(Uuid::from_u128(3));
    let n = kas_app::RUN_LOG_MAX_PER_PROJECT as u128 + 5;
    for i in 0..n {
        let run = sample_run(project, i + 1);
        write_all(&store, &run, ["x".into()]);
    }
    let now = OffsetDateTime::now_utc();
    let removed = store.prune(now).unwrap();
    assert!(removed >= 5, "removed={removed}");
    assert_eq!(
        store.list_project(project).unwrap().len(),
        kas_app::RUN_LOG_MAX_PER_PROJECT
    );
}

#[test]
fn two_hundred_k_lines_opens_once_and_finishes() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileRunLogStore::new(dir.path());
    let run = sample_run(ProjectId::from_uuid(Uuid::from_u128(7)), 1);
    let started = std::time::Instant::now();
    let mut writer: Box<dyn RunLogWriter> = store.open(&run).unwrap();
    for i in 0..200_000_u32 {
        writer
            .write_line(format!("line-{i} pad={}", "x".repeat(20)))
            .unwrap();
    }
    writer.finish().unwrap();
    assert!(
        started.elapsed() < std::time::Duration::from_secs(30),
        "elapsed={:?}",
        started.elapsed()
    );
    let size = store.size(&run).unwrap();
    assert!(size.lines > 0 || size.bytes > 0, "{size:?}");
    let page = store.read(&run, 1, 3).unwrap();
    assert_ne!(page, Vec::<RunLogLine>::new());
}
