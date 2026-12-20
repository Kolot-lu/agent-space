//! Heavy-queue admission, move/cancel and starting-slot races.

use super::support::{
    await_status, extra_project, fixture, fixture_with_limits, healthy_load, long_script,
    low_ram_load, quick_script, run_heavy, run_heavy_for,
};
use kas_app::{CommandLimits, ProjectScope};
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
        .kill(
            ProjectScope::Owner,
            a.id(),
            Killer::User,
            "free a slot".into(),
        )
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
    fx.service
        .move_to_front(ProjectScope::Owner, d.id())
        .unwrap();
    let d = fx.service.get(ProjectScope::Owner, d.id()).unwrap();
    match d.status() {
        CommandStatus::Queued { position: 1, .. } => {}
        other => panic!("expected front, got {other:?}"),
    }
    let cancelled = fx
        .service
        .cancel(ProjectScope::Owner, c.id(), Killer::User)
        .unwrap();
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
        fx.service
            .get(ProjectScope::Owner, second.id())
            .unwrap()
            .status(),
        CommandStatus::Queued { .. }
    ));
    assert_eq!(fx.runner.spawn_entries(), 1);
    gate.notify_waiters();
    let first = first_handle.await.unwrap().unwrap();
    assert!(matches!(first.status(), CommandStatus::Running { .. }));
    fx.runner.clear_spawn_gate();
}

fn queued_position(status: &CommandStatus) -> Option<u32> {
    match status {
        CommandStatus::Queued { position, .. } => Some(*position),
        _ => None,
    }
}

fn assert_queued_at(service: &kas_app::CommandService, id: kas_domain::CommandId, position: u32) {
    let run = service.get(ProjectScope::Owner, id).unwrap();
    assert_eq!(
        queued_position(run.status()),
        Some(position),
        "id={id} status={:?}",
        run.status()
    );
}

#[tokio::test]
async fn fair_share_alternates_two_projects() {
    let fx = fixture_with_limits(CommandLimits {
        heavy_cap: 1,
        ..CommandLimits::default()
    })
    .await;
    let (project_b, _root_b) = extra_project(&fx, "other").await;
    for pid in 1..=6 {
        fx.runner.push_script(long_script(pid));
    }
    let a1 = run_heavy_for(&fx, fx.project_id).await;
    let a2 = run_heavy_for(&fx, fx.project_id).await;
    let a3 = run_heavy_for(&fx, fx.project_id).await;
    let b1 = run_heavy_for(&fx, project_b).await;
    let b2 = run_heavy_for(&fx, project_b).await;
    let b3 = run_heavy_for(&fx, project_b).await;
    assert!(matches!(a1.status(), CommandStatus::Running { .. }));
    assert_queue_order(&fx.service, &[b1.id(), a2.id(), b2.id(), a3.id(), b3.id()]);
    let admitted = [a1.id(), b1.id(), a2.id(), b2.id(), a3.id(), b3.id()];
    for (index, current) in admitted.iter().enumerate() {
        await_status(&fx.service, *current, |status| {
            matches!(status, CommandStatus::Running { .. })
        })
        .await;
        if index + 1 == admitted.len() {
            break;
        }
        fx.service
            .kill(
                ProjectScope::Owner,
                *current,
                Killer::User,
                "next turn".into(),
            )
            .await
            .unwrap();
        assert_queue_order(&fx.service, &admitted[index + 2..]);
    }
}

fn assert_queue_order(service: &kas_app::CommandService, ids: &[kas_domain::CommandId]) {
    for (index, id) in ids.iter().enumerate() {
        let position = u32::try_from(index.saturating_add(1)).unwrap();
        assert_queued_at(service, *id, position);
    }
}

#[tokio::test]
async fn move_to_front_stays_inside_own_project() {
    let fx = fixture_with_limits(CommandLimits {
        heavy_cap: 1,
        ..CommandLimits::default()
    })
    .await;
    let (project_b, _root_b) = extra_project(&fx, "other").await;
    for pid in 1..=4 {
        fx.runner.push_script(long_script(pid));
    }
    let a1 = run_heavy_for(&fx, fx.project_id).await;
    let a2 = run_heavy_for(&fx, fx.project_id).await;
    let a3 = run_heavy_for(&fx, fx.project_id).await;
    let b1 = run_heavy_for(&fx, project_b).await;
    assert!(matches!(a1.status(), CommandStatus::Running { .. }));
    assert_queued_at(&fx.service, b1.id(), 1);
    assert_queued_at(&fx.service, a2.id(), 2);
    assert_queued_at(&fx.service, a3.id(), 3);
    fx.service
        .move_to_front(ProjectScope::Owner, a3.id())
        .unwrap();
    assert_queued_at(&fx.service, b1.id(), 1);
    assert_queued_at(&fx.service, a3.id(), 2);
    assert_queued_at(&fx.service, a2.id(), 3);
}
