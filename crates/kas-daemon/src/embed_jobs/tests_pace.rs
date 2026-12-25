//! Fast and throttled pace of the embed loop, decided before every batch.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::pacing::Pacer;
use super::test_support::{fixture, personal_governor};
use kas_app::testing::{FakeHostProbe, FakeSystemMonitor, save_named_agent};
use kas_app::{IndexPace, ResourceGovernor};
use kas_domain::{AgentCommand, AgentKind};
use std::sync::Arc;
use std::time::Duration;

const REENTRY: Duration = Duration::from_millis(30);

fn sample(governor: &ResourceGovernor, cpu: u8) {
    let mut load = FakeSystemMonitor::idle_personal_load();
    load.cpu_percent = cpu;
    let _ = governor.on_sample_with_own(&load, 0, 0);
}

fn pace(governor: &ResourceGovernor) -> IndexPace {
    governor.view().index_pace
}

struct Rig {
    fx: super::test_support::Fixture,
    probe: Arc<FakeHostProbe>,
    governor: Arc<ResourceGovernor>,
}

async fn rig() -> Rig {
    let fx = fixture(true).await;
    let (probe, governor) = personal_governor();
    sample(&governor, 10);
    Rig {
        fx,
        probe,
        governor,
    }
}

impl Rig {
    fn pacer(&self) -> Pacer<'_> {
        Pacer::new(
            &self.fx.deps,
            &self.fx.switch,
            &self.governor,
            Some(REENTRY),
        )
    }
}

#[tokio::test]
async fn idle_and_plugged_in_embeds_in_big_batches_with_short_rests() {
    let rig = rig().await;
    let plan = rig.pacer().next_batch().await.expect("runs");
    assert_eq!(plan.size, 32);
    assert_eq!(plan.rest_divisor, 4);
    assert_eq!(pace(&rig.governor), IndexPace::Fast);
}

#[tokio::test]
async fn switching_the_setting_off_restores_the_throttled_batch() {
    let rig = rig().await;
    rig.governor.set_fast_indexing(false).await.unwrap();
    let plan = rig.pacer().next_batch().await.expect("runs");
    assert_eq!((plan.size, plan.rest_divisor), (8, 1));
    assert_eq!(pace(&rig.governor), IndexPace::Throttled);
}

#[tokio::test]
async fn a_running_agent_turn_backs_off_and_speeds_up_again_after_it() {
    let rig = rig().await;
    let mut pacer = rig.pacer();
    assert_eq!(pacer.next_batch().await.expect("runs").size, 32);

    let agent = save_named_agent(&rig.fx.deps, rig.fx.project, "worker", AgentKind::Worker).await;
    let mut record = rig.fx.deps.agents.get(agent).await.unwrap().unwrap();
    for command in [
        AgentCommand::Start,
        AgentCommand::SessionReady,
        AgentCommand::TurnStarted,
    ] {
        record.apply(command).unwrap();
    }
    rig.fx.deps.agents.save(&record).await.unwrap();
    assert_eq!(pacer.next_batch().await.expect("runs").size, 8);
    assert_eq!(pace(&rig.governor), IndexPace::Throttled);

    record.apply(AgentCommand::TurnFinished).unwrap();
    rig.fx.deps.agents.save(&record).await.unwrap();
    assert_eq!(
        pacer.next_batch().await.expect("runs").size,
        8,
        "stays throttled right after backing off"
    );
    tokio::time::sleep(REENTRY * 2).await;
    assert_eq!(pacer.next_batch().await.expect("runs").size, 32);
}

#[tokio::test]
async fn load_from_other_programs_backs_off_at_once() {
    let rig = rig().await;
    let mut pacer = rig.pacer();
    assert_eq!(pacer.next_batch().await.expect("runs").size, 32);
    sample(&rig.governor, 60);
    assert_eq!(pacer.next_batch().await.expect("runs").size, 8);
}

#[tokio::test]
async fn own_cpu_does_not_count_as_load_from_others() {
    let rig = rig().await;
    let mut load = FakeSystemMonitor::idle_personal_load();
    load.cpu_percent = 55;
    for _ in 0..3 {
        let _ = rig.governor.on_sample_with_own(&load, 0, 50);
    }
    assert_eq!(rig.pacer().next_batch().await.expect("runs").size, 32);
}

#[tokio::test]
async fn unplugging_stops_indexing_on_a_personal_machine() {
    let rig = rig().await;
    let mut facts = FakeHostProbe::personal_8cpu_16gb();
    facts.on_battery = Some(true);
    rig.probe.set_facts(facts);
    sample(&rig.governor, 10);
    assert!(rig.pacer().next_batch().await.is_none());
}
