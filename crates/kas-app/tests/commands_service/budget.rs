//! Digest budget, run-log search/read, truncation and open-once throughput.

use super::support::{
    Fixture, await_deliveries, await_status, fixture, run_heavy, seed_idle_agent,
};
use kas_app::testing::{FakeProcessScript, FakeRunLogStore};
use kas_app::{RunLogStore, RunLogWriter, TRUNCATED_MIDDLE_MARKER};
use kas_domain::{CommandRun, CommandStatus, DIGEST_BUDGET, WaitMode};
use std::time::{Duration, Instant};

#[tokio::test]
async fn large_failing_run_digest_names_failures_and_stays_in_budget() {
    let fx = fixture().await;
    let agent = seed_idle_agent(&fx, "budget").await;
    let mut lines = Vec::new();
    for i in 0..2_000 {
        lines.push(format!("noise line {i} {}", "x".repeat(80)));
        if i == 800 {
            lines.push("FAIL suite::one".into());
            lines.push("FAILED suite::one".into());
        }
        if i == 900 {
            lines.push("FAIL suite::two".into());
            lines.push("Error: suite::two blew up".into());
        }
        if i == 1000 {
            lines.push("FAIL suite::three".into());
            lines.push("FAILED suite::three".into());
        }
        if i % 100 == 0 {
            lines.push(format!("progress {i} 3 0 2000"));
        }
    }
    fx.runner.push_script(FakeProcessScript {
        lines,
        exit_code: 101,
        delay: None,
        rss_bytes: Some(1024),
        pid: Some(11),
    });
    let run = run_heavy(&fx, Some(agent.id()), WaitMode::Notify).await;
    let _ = await_status(&fx.service, run.id(), CommandStatus::is_finished).await;
    await_deliveries(&fx, 1).await;
    let body = &fx.deliverer.recorded()[0].1;
    assert!(body.len() <= DIGEST_BUDGET, "len={}", body.len());
    assert!(body.contains("suite::one"), "{body}");
    assert!(body.contains("suite::two"), "{body}");
    assert!(body.contains("suite::three"), "{body}");
    let hits = fx.run_logs.search(&run, "suite::two", 5, 0).unwrap();
    assert!(
        hits.iter().any(|l| l.text.contains("suite::two")),
        "{hits:?}"
    );
    assert_eq!(fx.run_logs.open_count(), 1);
    let page = fx
        .service
        .read_log(kas_app::ProjectScope::Owner, run.id(), 1, 20);
    assert!(page.is_ok());
}

#[tokio::test]
async fn run_log_truncate_emits_middle_marker() {
    let store = FakeRunLogStore::with_caps(300, 120);
    let fx = fixture().await;
    let agent = seed_idle_agent(&fx, "trunc").await;
    fx.runner.push_script(FakeProcessScript {
        lines: vec!["hi".into()],
        exit_code: 0,
        delay: None,
        rss_bytes: None,
        pid: Some(1),
    });
    let run = run_heavy(&fx, Some(agent.id()), WaitMode::Detached).await;
    let run = await_status(&fx.service, run.id(), |s| {
        matches!(s, CommandStatus::Exited { .. })
    })
    .await;
    let mut writer: Box<dyn RunLogWriter> = store.open(&run).unwrap();
    for i in 0..50 {
        writer.write_line(format!("pad-{i:02} unique-{i}")).unwrap();
    }
    writer.finish().unwrap();
    let size = store.size(&run).unwrap();
    assert!(size.truncated_middle, "{size:?}");
    assert_eq!(size.lines, 50, "{size:?}");
    let read = store.read(&run, 1, 8).unwrap();
    assert!(
        read.iter()
            .any(|l| l.text.starts_with(TRUNCATED_MIDDLE_MARKER)),
        "{read:?}"
    );
    let from = size.lines.saturating_sub(4);
    let tail = store.read(&run, from, 5).unwrap();
    let content: Vec<_> = tail.iter().filter(|l| l.number > 0).collect();
    assert_eq!(content.len(), 5, "{tail:?}");
    assert_eq!(content[0].number, from, "{tail:?}");
    assert_eq!(content[4].number, size.lines, "{tail:?}");
    let hits = store.search(&run, "unique-49", 1, 0).unwrap();
    let hit = hits
        .iter()
        .find(|l| l.text.contains("unique-49"))
        .unwrap_or_else(|| panic!("{hits:?}"));
    assert_eq!(hit.number, 50, "{hits:?}");
}

/// Runs a command that prints `count` lines and returns how long it took to finish.
async fn timed_run(count: usize) -> (Fixture, CommandRun, Duration) {
    let fx = fixture().await;
    let agent = seed_idle_agent(&fx, "throughput").await;
    let lines: Vec<String> = (0..count)
        .map(|i| format!("line-{i} {}", "y".repeat(16)))
        .collect();
    fx.runner.push_script(FakeProcessScript {
        lines,
        exit_code: 0,
        delay: None,
        rss_bytes: Some(512),
        pid: Some(42),
    });
    let started = Instant::now();
    let run = run_heavy(&fx, Some(agent.id()), WaitMode::Detached).await;
    let run = await_status(&fx.service, run.id(), |s| {
        matches!(s, CommandStatus::Exited { .. })
    })
    .await;
    let elapsed = started.elapsed();
    (fx, run, elapsed)
}

#[tokio::test]
async fn two_hundred_k_lines_open_once_and_keep_their_pace() {
    let (_, _, small) = timed_run(20_000).await;
    let (fx, run, large) = timed_run(200_000).await;
    assert_eq!(fx.run_logs.open_count(), 1);
    let hits = fx.run_logs.search(&run, "line-199999", 1, 0).unwrap();
    assert!(
        hits.iter().any(|l| l.text.contains("line-199999")),
        "{hits:?}"
    );
    // Compared with a run of the same test, so a busy computer slows both. Ten times the
    // lines cost about ten times as much; cost that grows per line would be near a hundred.
    let allowed = small.max(Duration::from_millis(500)) * 40;
    assert!(
        large <= allowed,
        "20k lines: {small:?}, 200k lines: {large:?}"
    );
}
