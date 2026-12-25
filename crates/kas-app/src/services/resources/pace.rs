//! Fast-versus-throttled pace for background indexing.

use super::profile_table::{
    FAST_INDEX_CPU_DIV, FAST_INDEX_MAX_OTHER_CPU, FAST_INDEX_MAX_SWAP, FAST_INDEX_MAX_THREADS,
    FAST_INDEX_MIN_RAM_AVAILABLE,
};
use crate::ports::{HostFacts, IndexPace, SystemLoad};

/// The mean covers about a minute of samples taken every two seconds.
const MEAN_SAMPLES: i32 = 30;
/// Fixed-point scale of the mean.
const SCALE: i32 = 256;

/// CPU use by other programs: the latest reading and a one-minute exponential mean.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct OtherCpu {
    instant: u8,
    mean_scaled: i32,
    primed: bool,
}

impl OtherCpu {
    /// Records one sample: system CPU minus this process's own share.
    pub(super) fn record(&mut self, load: &SystemLoad, own_percent: u8) {
        let other = load.cpu_percent.saturating_sub(own_percent);
        self.instant = other;
        let target = i32::from(other) * SCALE;
        self.mean_scaled = if self.primed {
            self.mean_scaled + (target - self.mean_scaled) / MEAN_SAMPLES
        } else {
            target
        };
        self.primed = true;
    }

    /// The larger of the latest reading and the mean, so a spike backs indexing off at once.
    pub(super) fn level(self) -> u8 {
        let mean = u8::try_from((self.mean_scaled / SCALE).clamp(0, 100)).unwrap_or(100);
        self.instant.max(mean)
    }

    fn primed(self) -> bool {
        self.primed
    }
}

/// What the embed loop should do for the next batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexPlan {
    /// Chosen pace.
    pub pace: IndexPace,
    /// ONNX threads for the fast pace; `None` when throttled (the gate's threads apply).
    pub fast_threads: Option<u16>,
}

/// Inputs that decide the pace besides the host facts.
pub(super) struct PaceInputs {
    pub(super) enabled: bool,
    pub(super) other_cpu: OtherCpu,
    pub(super) busy_agents: u32,
}

/// Decides the pace. Fast needs the setting on, mains power (or no battery), low CPU use by
/// other programs, no running agent turn and normal memory pressure.
#[must_use]
pub(super) fn plan_pace(facts: &HostFacts, load: &SystemLoad, inputs: &PaceInputs) -> IndexPlan {
    let fast = inputs.enabled
        && inputs.other_cpu.primed()
        && facts.on_battery != Some(true)
        && inputs.busy_agents == 0
        && inputs.other_cpu.level() < FAST_INDEX_MAX_OTHER_CPU
        && load.available_ram_percent() >= FAST_INDEX_MIN_RAM_AVAILABLE
        && load.swap_used_percent < FAST_INDEX_MAX_SWAP;
    if !fast {
        return IndexPlan {
            pace: IndexPace::Throttled,
            fast_threads: None,
        };
    }
    let threads = (facts.logical_cpus / FAST_INDEX_CPU_DIV).clamp(1, FAST_INDEX_MAX_THREADS);
    IndexPlan {
        pace: IndexPace::Fast,
        fast_threads: Some(threads),
    }
}

#[cfg(test)]
fn index_plan(
    facts: &HostFacts,
    load: &SystemLoad,
    enabled: bool,
    other_cpu_percent: u8,
    busy_agents: u32,
) -> IndexPlan {
    let mut other_cpu = OtherCpu::default();
    other_cpu.record(
        &SystemLoad {
            cpu_percent: other_cpu_percent,
            ..load.clone()
        },
        0,
    );
    plan_pace(
        facts,
        load,
        &PaceInputs {
            enabled,
            other_cpu,
            busy_agents,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::OffsetDateTime;

    fn facts(on_battery: Option<bool>) -> HostFacts {
        HostFacts {
            logical_cpus: 10,
            ram_total_bytes: 16 << 30,
            on_battery,
            has_battery: on_battery.is_some(),
            desktop_session: true,
            container: false,
        }
    }

    fn load(available: u8, swap: u8) -> SystemLoad {
        SystemLoad {
            ram_used_percent: 100 - available,
            ram_total_bytes: 1_000,
            ram_available_bytes: u64::from(available) * 10,
            swap_used_percent: swap,
            cpu_percent: 0,
            sampled_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    fn pace(on_battery: Option<bool>, cpu: u8, busy: u32, enabled: bool) -> IndexPace {
        index_plan(&facts(on_battery), &load(80, 0), enabled, cpu, busy).pace
    }

    #[test]
    fn idle_on_power_is_fast_with_half_the_cores() {
        let plan = index_plan(&facts(Some(false)), &load(80, 0), true, 5, 0);
        assert_eq!(plan.pace, IndexPace::Fast);
        assert_eq!(plan.fast_threads, Some(5));
    }

    #[test]
    fn desktop_without_battery_is_fast() {
        assert_eq!(pace(None, 5, 0, true), IndexPace::Fast);
    }

    #[test]
    fn each_condition_alone_forces_throttled() {
        assert_eq!(pace(Some(true), 5, 0, true), IndexPace::Throttled);
        assert_eq!(pace(Some(false), 30, 0, true), IndexPace::Throttled);
        assert_eq!(pace(Some(false), 5, 1, true), IndexPace::Throttled);
        assert_eq!(pace(Some(false), 5, 0, false), IndexPace::Throttled);
        let host = facts(Some(false));
        assert_eq!(
            index_plan(&host, &load(39, 0), true, 5, 0).pace,
            IndexPace::Throttled
        );
        assert_eq!(
            index_plan(&host, &load(80, 25), true, 5, 0).pace,
            IndexPace::Throttled
        );
    }

    #[test]
    fn threads_are_capped_and_never_zero() {
        let mut host = facts(None);
        host.logical_cpus = 64;
        assert_eq!(
            index_plan(&host, &load(80, 0), true, 0, 0).fast_threads,
            Some(8)
        );
        host.logical_cpus = 1;
        assert_eq!(
            index_plan(&host, &load(80, 0), true, 0, 0).fast_threads,
            Some(1)
        );
    }

    #[test]
    fn no_samples_yet_stays_throttled() {
        let inputs = PaceInputs {
            enabled: true,
            other_cpu: OtherCpu::default(),
            busy_agents: 0,
        };
        let plan = plan_pace(&facts(None), &load(80, 0), &inputs);
        assert_eq!(plan.pace, IndexPace::Throttled);
    }

    #[test]
    fn other_cpu_excludes_own_share_and_a_spike_wins_over_the_mean() {
        let mut cpu = OtherCpu::default();
        let mut sample = load(80, 0);
        sample.cpu_percent = 60;
        cpu.record(&sample, 55);
        assert_eq!(cpu.level(), 5);
        for _ in 0..30 {
            cpu.record(&sample, 55);
        }
        sample.cpu_percent = 90;
        cpu.record(&sample, 55);
        assert_eq!(cpu.level(), 35);
    }

    #[test]
    fn a_long_busy_stretch_keeps_the_mean_high_after_a_quiet_reading() {
        let mut cpu = OtherCpu::default();
        let mut sample = load(80, 0);
        sample.cpu_percent = 90;
        for _ in 0..40 {
            cpu.record(&sample, 0);
        }
        sample.cpu_percent = 0;
        cpu.record(&sample, 0);
        assert!(cpu.level() >= FAST_INDEX_MAX_OTHER_CPU);
    }
}
