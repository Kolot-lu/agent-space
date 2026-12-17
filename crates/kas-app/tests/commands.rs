//! Smoke tests for command-port fakes and admission defaults.

use kas_app::ports::{CommandRunner, ProgressParsers, RunningProcess, SystemLoad, SystemMonitor};
use kas_app::testing::{
    FakeCommandRunner, FakeProcessScript, FakeProgressParsers, FakeSystemMonitor,
};
use kas_app::{CommandLimits, admit};
use kas_domain::{CommandProgress, QueueReason};
use std::time::Duration;
use time::OffsetDateTime;

#[test]
fn fake_system_monitor_smoke() {
    let monitor = FakeSystemMonitor::new();
    let load = SystemLoad {
        ram_used_percent: 40,
        ram_total_bytes: 8 << 30,
        ram_available_bytes: 5 << 30,
        swap_used_percent: 1,
        cpu_percent: 22,
        sampled_at: OffsetDateTime::UNIX_EPOCH,
    };
    monitor.set_load(load.clone());
    assert_eq!(monitor.sample(), load);
}

#[tokio::test]
async fn fake_command_runner_smoke() {
    let runner = FakeCommandRunner::new();
    runner.push_script(FakeProcessScript {
        lines: vec!["hello".into(), "world".into()],
        exit_code: 0,
        delay: None,
        rss_bytes: Some(4096),
        pid: Some(99),
    });
    let process = runner
        .spawn(&["echo".into()], std::path::Path::new("/"), &[])
        .await
        .unwrap();
    assert_eq!(process.pid(), Some(99));
    assert_eq!(process.tree_rss_bytes(), Some(4096));
    assert_eq!(process.next_line().await.as_deref(), Some("hello"));
    assert_eq!(process.next_line().await.as_deref(), Some("world"));
    assert_eq!(process.next_line().await, None);
    assert_eq!(process.wait().await.unwrap(), 0);
    let spawned = runner.spawned();
    assert_eq!(spawned.len(), 1);
    assert!(!spawned[0].was_killed());
}

#[tokio::test]
async fn fake_process_kill_returns_137() {
    let runner = FakeCommandRunner::new();
    runner.push_script(FakeProcessScript {
        lines: vec!["slow".into()],
        exit_code: 0,
        delay: Some(Duration::from_secs(60)),
        rss_bytes: None,
        pid: Some(1),
    });
    let _boxed = runner
        .spawn(&["sleep".into()], std::path::Path::new("/"), &[])
        .await
        .unwrap();
    let process = runner.spawned()[0].clone();
    let wait = {
        let process = process.clone();
        tokio::spawn(async move { process.wait().await })
    };
    tokio::time::sleep(Duration::from_millis(20)).await;
    process.kill_tree().await.unwrap();
    assert_eq!(wait.await.unwrap().unwrap(), 137);
    assert!(process.was_killed());
}

#[test]
fn fake_progress_parsers_smoke() {
    let parsers = FakeProgressParsers::new();
    let mut parser = parsers.for_argv(&["cargo".into(), "test".into()]).unwrap();
    assert_eq!(
        parser.feed("progress 3 1 2 10"),
        Some(CommandProgress::Tests {
            passed: 3,
            failed: 1,
            skipped: 2,
            total: Some(10),
        })
    );
    assert_eq!(parser.feed("noise"), None);
}

#[test]
fn admit_defaults_and_priority() {
    assert_eq!(
        CommandLimits::default(),
        CommandLimits {
            heavy_cap: 2,
            min_ram_available_percent: 15,
            max_cpu_percent: 90,
            act_ram_percent: 95,
            memory_policy: kas_app::MemoryPolicy::Ask,
        }
    );
    let load = SystemLoad {
        ram_used_percent: 90,
        ram_total_bytes: 1,
        ram_available_bytes: 0,
        swap_used_percent: 0,
        cpu_percent: 99,
        sampled_at: OffsetDateTime::UNIX_EPOCH,
    };
    assert_eq!(
        admit(&load, 2, &CommandLimits::default()),
        Err(QueueReason::HeavyCap { running: 2, cap: 2 })
    );
}
