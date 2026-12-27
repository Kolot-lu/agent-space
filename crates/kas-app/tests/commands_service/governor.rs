//! Governor Auto/Manual limits wired through [`CommandService`].

use super::support::{fixture, fixture_with_limits};
use kas_app::ports::{CommandRunner, ProgressParsers, SystemMonitor};
use kas_app::ports::{LimitsMode, SystemLoad};
use kas_app::testing::{FakeCommandRunner, FakeProgressParsers, FakeSystemMonitor};
use kas_app::testing::{
    FakeHostProbe, FakeSettingsRepo, RecordingEventBus, auto_governor, auto_governor_on,
};
use kas_app::{
    BackgroundGate, CommandDeps, CommandLimits, CommandService, DeviceProfile, IndexPace,
    PauseReason, ProfileSource, SettingsRepo,
};
use std::sync::Arc;
use time::OffsetDateTime;

#[tokio::test]
async fn auto_personal_eight_cpu_uses_table_heavy_cap() {
    let fx = auto_fixture().await;
    let (_, _, limits) = fx.service.load();
    assert_eq!(limits.heavy_cap, 1);
    assert_eq!(fx.governor.view().limits_mode, LimitsMode::Auto);
    assert_eq!(fx.governor.budget().profile, DeviceProfile::Personal);
}

#[tokio::test]
async fn set_limits_switches_to_manual_and_saved_values_win() {
    let fx = auto_fixture().await;
    let manual = CommandLimits {
        heavy_cap: 3,
        ..CommandLimits::default()
    };
    fx.service.set_limits(manual.clone()).await.unwrap();
    let (_, _, limits) = fx.service.load();
    assert_eq!(limits, manual);
    assert_eq!(fx.governor.view().limits_mode, LimitsMode::Manual);
    let view = fx.governor.view();
    assert_eq!(view.limits, manual);
    assert_ne!(view.auto_limits, manual);
    assert_eq!(
        view.auto_limits,
        kas_app::derived_limits(&view.budget, &view.facts)
    );
    let stored = fx.settings.load_resources().await.unwrap();
    assert_eq!(stored.limits_mode, LimitsMode::Manual);
}

#[tokio::test]
async fn use_automatic_limits_restores_derived_cap() {
    let fx = auto_fixture().await;
    fx.service
        .set_limits(CommandLimits {
            heavy_cap: 3,
            ..CommandLimits::default()
        })
        .await
        .unwrap();
    fx.service.use_automatic_limits().await.unwrap();
    let (_, _, limits) = fx.service.load();
    assert_eq!(limits.heavy_cap, 1);
    assert_eq!(fx.governor.view().limits_mode, LimitsMode::Auto);
}

#[tokio::test]
async fn set_profile_user_then_detect_again() {
    let fx = auto_fixture().await;
    let view = fx
        .governor
        .set_profile(Some(DeviceProfile::Dedicated))
        .await
        .unwrap();
    assert_eq!(view.budget.profile, DeviceProfile::Dedicated);
    assert_eq!(view.budget.source, ProfileSource::User);
    assert_eq!(fx.governor.budget().source, ProfileSource::User);
    let stored = fx.settings.load_resources().await.unwrap();
    assert_eq!(stored.profile, Some(DeviceProfile::Dedicated));
    let view = fx.governor.set_profile(None).await.unwrap();
    assert_eq!(view.budget.source, ProfileSource::Detected);
    assert_eq!(view.budget.profile, DeviceProfile::Personal);
}

#[tokio::test]
async fn stored_legacy_limits_load_as_manual() {
    let settings = FakeSettingsRepo::new();
    settings
        .save_command_limits(&CommandLimits::default())
        .await
        .unwrap();
    let stored = settings.load_resources().await.unwrap();
    assert_eq!(stored.limits_mode, LimitsMode::Manual);
    let fresh = FakeSettingsRepo::new();
    let stored = fresh.load_resources().await.unwrap();
    assert_eq!(stored.limits_mode, LimitsMode::Auto);
}

#[tokio::test]
async fn auto_mode_reapplies_derived_limits_after_profile_change() {
    let fx = auto_fixture().await;
    assert_eq!(fx.service.load().2.heavy_cap, 1);
    fx.governor
        .set_profile(Some(DeviceProfile::Dedicated))
        .await
        .unwrap();
    fx.service.tick().await;
    assert_eq!(fx.service.load().2.heavy_cap, 2);
}

struct AutoFx {
    service: Arc<CommandService>,
    governor: Arc<kas_app::ResourceGovernor>,
    settings: Arc<FakeSettingsRepo>,
}

async fn auto_fixture() -> AutoFx {
    let base = fixture().await;
    let probe = Arc::new(FakeHostProbe::new());
    let settings = Arc::new(FakeSettingsRepo::new());
    let bus = Arc::new(RecordingEventBus::new());
    let governor = auto_governor(
        Arc::clone(&settings) as Arc<dyn kas_app::SettingsRepo>,
        Arc::clone(&probe) as Arc<dyn kas_app::HostProbe>,
    );
    let monitor = Arc::new(FakeSystemMonitor::new());
    monitor.set_load(SystemLoad {
        ram_used_percent: 40,
        ram_total_bytes: 16 << 30,
        ram_available_bytes: 10 << 30,
        swap_used_percent: 0,
        cpu_percent: 20,
        sampled_at: OffsetDateTime::UNIX_EPOCH,
    });
    let service = CommandService::new(
        CommandDeps {
            runner: Arc::new(FakeCommandRunner::new()) as Arc<dyn CommandRunner>,
            monitor: monitor as Arc<dyn SystemMonitor>,
            parsers: Arc::new(FakeProgressParsers::new()) as Arc<dyn ProgressParsers>,
            clock: Arc::clone(&base.clock) as Arc<dyn kas_app::Clock>,
            ids: Arc::clone(&base.deps.ids),
            bus: Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
            deliverer: Arc::clone(&base.deliverer) as Arc<dyn kas_app::MessageDeliverer>,
            agents: Arc::clone(&base.deps.agents),
            projects: Arc::clone(&base.deps.projects),
            settings: Arc::clone(&settings) as Arc<dyn kas_app::SettingsRepo>,
            storage: None,
            run_logs: None,
            output_bytes: None,
            journal: None,
            history: None,
        },
        Arc::clone(&governor),
    );
    AutoFx {
        service,
        governor,
        settings,
    }
}

#[test]
fn on_sample_reports_gate_change_once() {
    let probe = Arc::new(FakeHostProbe::new());
    let governor = auto_on_probe(Arc::clone(&probe));
    let load = idle_personal_load();
    assert!(!governor.on_sample(&load, 0));
    flip_to_battery(&probe);
    assert!(governor.on_sample(&load, 0));
    assert_eq!(
        governor.background(),
        BackgroundGate::Paused {
            reason: PauseReason::OnBattery,
        }
    );
    assert!(!governor.on_sample(&load, 0));
}

#[tokio::test]
async fn governor_publishes_one_event_per_change_and_setter() {
    let probe = Arc::new(FakeHostProbe::new());
    let bus = Arc::new(RecordingEventBus::new());
    let governor = auto_governor_on(
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        Arc::new(FakeSettingsRepo::new()) as Arc<dyn kas_app::SettingsRepo>,
        Arc::clone(&probe) as Arc<dyn kas_app::HostProbe>,
    );
    let load = idle_personal_load();
    assert!(!governor.on_sample(&load, 0));
    assert_eq!(resources_changed_count(&bus), 0);
    flip_to_battery(&probe);
    assert!(governor.on_sample(&load, 0));
    assert_eq!(resources_changed_count(&bus), 1);
    assert!(!governor.on_sample(&load, 0));
    assert_eq!(resources_changed_count(&bus), 1);
    governor
        .set_profile(Some(DeviceProfile::Dedicated))
        .await
        .unwrap();
    assert_eq!(resources_changed_count(&bus), 2);
    governor
        .set_manual_limits(CommandLimits::default())
        .await
        .unwrap();
    assert_eq!(resources_changed_count(&bus), 3);
    governor.use_automatic_limits().await.unwrap();
    assert_eq!(resources_changed_count(&bus), 4);
}

#[tokio::test]
async fn fast_indexing_toggle_persists_and_pace_changes_publish_once() {
    let bus = Arc::new(RecordingEventBus::new());
    let settings = Arc::new(FakeSettingsRepo::new());
    let governor = auto_governor_on(
        Arc::clone(&bus) as Arc<dyn kas_app::EventBus>,
        Arc::clone(&settings) as Arc<dyn kas_app::SettingsRepo>,
        Arc::new(FakeHostProbe::new()) as Arc<dyn kas_app::HostProbe>,
    );
    assert!(governor.view().fast_indexing);
    assert_eq!(governor.view().index_pace, IndexPace::Throttled);
    assert_eq!(
        governor.plan_indexing(0, true).pace,
        IndexPace::Throttled,
        "no load sample yet"
    );
    governor.on_sample_with_own(&idle_personal_load(), 0, 0);
    let plan = governor.plan_indexing(0, true);
    assert_eq!((plan.pace, plan.fast_threads), (IndexPace::Fast, Some(4)));
    assert_eq!(resources_changed_count(&bus), 1);
    assert_eq!(governor.plan_indexing(0, true).pace, IndexPace::Fast);
    assert_eq!(
        resources_changed_count(&bus),
        1,
        "same pace publishes nothing"
    );
    assert_eq!(governor.plan_indexing(1, true).pace, IndexPace::Throttled);
    assert_eq!(governor.plan_indexing(0, false).pace, IndexPace::Throttled);

    let view = governor.set_fast_indexing(false).await.unwrap();
    assert!(!view.fast_indexing);
    assert!(!settings.load_resources().await.unwrap().fast_indexing);
    assert_eq!(governor.plan_indexing(0, true).pace, IndexPace::Throttled);
}

fn auto_on_probe(probe: Arc<FakeHostProbe>) -> Arc<kas_app::ResourceGovernor> {
    auto_governor(
        Arc::new(FakeSettingsRepo::new()) as Arc<dyn kas_app::SettingsRepo>,
        probe as Arc<dyn kas_app::HostProbe>,
    )
}

fn idle_personal_load() -> SystemLoad {
    FakeSystemMonitor::idle_personal_load()
}

fn flip_to_battery(probe: &FakeHostProbe) {
    let mut facts = FakeHostProbe::personal_8cpu_16gb();
    facts.on_battery = Some(true);
    probe.set_facts(facts);
}

fn resources_changed_count(bus: &RecordingEventBus) -> usize {
    bus.published()
        .into_iter()
        .filter(|event| matches!(event, kas_app::AppEvent::ResourcesChanged { .. }))
        .count()
}

#[tokio::test]
async fn manual_fixture_keeps_explicit_cap() {
    let fx = fixture_with_limits(CommandLimits {
        heavy_cap: 2,
        ..CommandLimits::default()
    })
    .await;
    assert_eq!(fx.service.load().2.heavy_cap, 2);
}
