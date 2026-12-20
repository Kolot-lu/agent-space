//! Memory-guard tick behaviour: warn notes, Auto kill, cool-down, persistence.

use super::support::{
    await_deliveries, await_status, fixture, fixture_with_limits, long_script, run_heavy,
    seed_coordinator, seed_idle_agent,
};
use kas_app::testing::FakeSystemMonitor;
use kas_app::{AppError, CommandLimits, MemoryPolicy, ProjectScope, SettingsRepo};
use kas_domain::{CommandStatus, Killer, WaitMode};
use std::time::Duration;

async fn start_two_heavy(
    fx: &super::support::Fixture,
) -> (kas_domain::CommandId, kas_domain::CommandId) {
    let worker = seed_idle_agent(fx, "w1").await;
    fx.runner.push_script(long_script(11));
    fx.runner.push_script(long_script(12));
    let first = run_heavy(fx, Some(worker.id()), WaitMode::Detached).await;
    await_status(&fx.service, first.id(), |s| {
        matches!(s, CommandStatus::Running { .. })
    })
    .await;
    fx.clock.advance(Duration::from_secs(1));
    let second = run_heavy(fx, Some(worker.id()), WaitMode::Detached).await;
    await_status(&fx.service, second.id(), |s| {
        matches!(s, CommandStatus::Running { .. })
    })
    .await;
    (first.id(), second.id())
}

#[tokio::test]
async fn auto_warns_once_and_kills_newest_with_cooldown() {
    let fx = fixture_with_limits(CommandLimits {
        memory_policy: MemoryPolicy::Auto,
        ..CommandLimits::default()
    })
    .await;
    let coord = seed_coordinator(&fx).await;
    let (older, newer) = start_two_heavy(&fx).await;
    fx.monitor.set_load(FakeSystemMonitor::load_with_ram(80));
    fx.service.tick().await;
    assert_eq!(fx.deliverer.recorded().len(), 0);
    fx.monitor.set_load(FakeSystemMonitor::load_with_ram(88));
    fx.service.tick().await;
    await_deliveries(&fx, 1).await;
    let notes = fx.deliverer.recorded();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].0, coord.id());
    assert!(notes[0].1.contains("Memory at 88 %"));
    fx.monitor.set_load(FakeSystemMonitor::load_with_ram(96));
    fx.service.tick().await;
    let killed = await_status(&fx.service, newer, |s| {
        matches!(
            s,
            CommandStatus::Killed {
                by: Killer::Guard,
                ..
            }
        )
    })
    .await;
    assert!(matches!(
        killed.status(),
        CommandStatus::Killed {
            by: Killer::Guard,
            reason,
            ..
        } if reason.contains("memory at 96 %")
    ));
    let after_first_kill = fx.deliverer.recorded().len();
    fx.monitor.set_load(FakeSystemMonitor::load_with_ram(96));
    fx.service.tick().await;
    assert_eq!(fx.deliverer.recorded().len(), after_first_kill);
    assert!(matches!(
        fx.service.get(ProjectScope::Owner, older).unwrap().status(),
        CommandStatus::Running { .. }
    ));
    fx.clock.advance(Duration::from_secs(15));
    fx.service.tick().await;
    await_status(&fx.service, older, |s| {
        matches!(
            s,
            CommandStatus::Killed {
                by: Killer::Guard,
                ..
            }
        )
    })
    .await;
}

#[tokio::test]
async fn ask_and_warn_never_kill() {
    for policy in [MemoryPolicy::Ask, MemoryPolicy::Warn] {
        let fx = fixture_with_limits(CommandLimits {
            memory_policy: policy,
            ..CommandLimits::default()
        })
        .await;
        let _coord = seed_coordinator(&fx).await;
        let (first, second) = start_two_heavy(&fx).await;
        fx.monitor.set_load(FakeSystemMonitor::load_with_ram(96));
        fx.service.tick().await;
        assert!(matches!(
            fx.service.get(ProjectScope::Owner, first).unwrap().status(),
            CommandStatus::Running { .. }
        ));
        assert!(matches!(
            fx.service
                .get(ProjectScope::Owner, second)
                .unwrap()
                .status(),
            CommandStatus::Running { .. }
        ));
    }
}

#[tokio::test]
async fn limits_persist_and_invalid_rejected() {
    let fx = fixture().await;
    let ok = CommandLimits {
        heavy_cap: 3,
        min_ram_available_percent: 10,
        max_cpu_percent: 80,
        act_ram_percent: 96,
        memory_policy: MemoryPolicy::Auto,
    };
    fx.service.set_limits(ok.clone()).await.unwrap();
    let loaded = fx
        .settings
        .load_command_limits()
        .await
        .unwrap()
        .expect("saved");
    assert_eq!(loaded, ok);
    let (_, _, current) = fx.service.load();
    assert_eq!(current, ok);
    let err = fx
        .service
        .set_limits(CommandLimits {
            min_ram_available_percent: 15,
            act_ram_percent: 85,
            ..CommandLimits::default()
        })
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Validation(_)));
    let err = fx
        .service
        .set_limits(CommandLimits {
            act_ram_percent: 100,
            ..CommandLimits::default()
        })
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Validation(_)));
}
