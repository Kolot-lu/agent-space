//! Heavy-queue admission, move/cancel and starting-slot races.

use super::support::{
    await_status, fixture, fixture_with_limits, healthy_load, long_script, low_ram_load,
    quick_script, run_heavy,
};
use kas_app::CommandLimits;
use kas_domain::{CommandStatus, Killer, QueueReason, WaitMode};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

#[tokio::test]
async fn heavy_cap_queues_third_then_starts() {
    let fx = fixture().await;
    fx.runner.push_script(long_script(1));
    fx.runner.push_script(long_script(2));
    fx.runner.push_script(quick_script(vec!["done"], 0));
    let a = run_heavy(&fx, None, WaitMode::Detached).await;
    let b = run_heavy(&fx, None, WaitMode::Detached).await;
    let c = run_heavy(&fx, None, WaitMode::Detached).await;
    assert!(matches!(a.status(), CommandStatus::Running { .. }));
    assert!(matches!(b.status(), CommandStatus::Running { .. }));
    match c.status() {
        CommandStatus::Queued {
            position: 1,
            reason: QueueReason::HeavyCap { running: 2, cap: 2 },
        } => {}
        other => panic!("expected HeavyCap queue, got {other:?}"),
    }
    fx.service
        .kill(a.id(), Killer::User, "free a slot".into())
        .await
        .unwrap();
    let c = await_status(&fx.service, c.id(), |s| {
        matches!(
            s,
            CommandStatus::Running { .. } | CommandStatus::Exited { .. }
        )
    })
    .await;
    assert!(matches!(
        c.status(),
        CommandStatus::Running { .. } | CommandStatus::Exited { .. }
    ));
    let _ = b;
}

#[tokio::test]
async fn memory_blocks_until_tick_recovers() {
    let fx = fixture().await;
    fx.monitor.set_load(low_ram_load());
    fx.runner.push_script(quick_script(vec!["ok"], 0));
    let run = run_heavy(&fx, None, WaitMode::Detached).await;
    match run.status() {
        CommandStatus::Queued {
            reason: QueueReason::Memory { used_percent: 90 },
            ..
        } => {}
        other => panic!("expected Memory queue, got {other:?}"),
    }
    fx.monitor.set_load(healthy_load());
    fx.service.tick().await;
    let run = await_status(&fx.service, run.id(), |s| {
        !matches!(s, CommandStatus::Queued { .. })
    })
    .await;
    assert!(matches!(
        run.status(),
        CommandStatus::Running { .. } | CommandStatus::Exited { .. }
    ));
}

#[tokio::test]
async fn move_to_front_and_cancel_queued() {
    let fx = fixture().await;
    fx.runner.push_script(long_script(1));
    fx.runner.push_script(long_script(2));
    fx.runner.push_script(quick_script(vec!["c"], 0));
    fx.runner.push_script(quick_script(vec!["d"], 0));
    let _a = run_heavy(&fx, None, WaitMode::Detached).await;
    let _b = run_heavy(&fx, None, WaitMode::Detached).await;
    let c = run_heavy(&fx, None, WaitMode::Detached).await;
    let d = run_heavy(&fx, None, WaitMode::Detached).await;
    fx.service.move_to_front(d.id()).unwrap();
    let d = fx.service.get(d.id()).unwrap();
    match d.status() {
        CommandStatus::Queued { position: 1, .. } => {}
        other => panic!("expected front, got {other:?}"),
    }
    let cancelled = fx.service.cancel(c.id(), Killer::User).unwrap();
    assert!(matches!(
        cancelled.status(),
        CommandStatus::Cancelled { by: Killer::User }
    ));
}

#[tokio::test]
async fn heavy_cap_counts_starting_during_slow_spawn() {
    let fx = fixture_with_limits(CommandLimits {
        heavy_cap: 1,
        ..CommandLimits::default()
    })
    .await;
    let gate = Arc::new(Notify::new());
    fx.runner.set_spawn_gate(Arc::clone(&gate));
    fx.runner.push_script(long_script(1));
    fx.runner.push_script(long_script(2));
    let service = Arc::clone(&fx.service);
    let first_req = super::support::heavy_req(&fx, None, WaitMode::Detached);
    let first_handle = tokio::spawn(async move { service.run(first_req).await });
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while fx.runner.spawn_entries() < 1 {
        assert!(
            tokio::time::Instant::now() <= deadline,
            "spawn never entered"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let second = run_heavy(&fx, None, WaitMode::Detached).await;
    match second.status() {
        CommandStatus::Queued {
            reason: QueueReason::HeavyCap { running: 1, cap: 1 },
            ..
        } => {}
        other => panic!("expected HeavyCap while first is starting, got {other:?}"),
    }
    fx.service.tick().await;
    assert!(matches!(
        fx.service.get(second.id()).unwrap().status(),
        CommandStatus::Queued { .. }
    ));
    assert_eq!(fx.runner.spawn_entries(), 1);
    gate.notify_waiters();
    let first = first_handle.await.unwrap().unwrap();
    assert!(matches!(first.status(), CommandStatus::Running { .. }));
    fx.runner.clear_spawn_gate();
}
