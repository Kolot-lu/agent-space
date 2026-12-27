//! Pure rules of the light lane: which command is small, and whether there is room for it.

use crate::ports::{RunSample, SystemLoad};
use time::Duration;

/// Successful, measured runs a command needs before it counts as light.
pub(super) const LIGHT_MIN_RUNS: usize = 3;
/// No kept run of a light command took longer than this.
pub(super) const LIGHT_MAX_DURATION: Duration = Duration::minutes(3);
/// A light command never used more than this fraction of the machine's memory.
pub(super) const LIGHT_MEMORY_DIVISOR: u64 = 6;
/// Room kept for a running heavy command whose past peak is unknown: this fraction of the
/// machine's memory on top of what it uses now.
pub(super) const UNKNOWN_HEAVY_GROWTH_DIVISOR: u64 = 8;
/// The lane stays closed above this CPU use, averaged over [`CPU_SAMPLES`] ticks.
pub(super) const LANE_MAX_CPU_PERCENT: u32 = 60;
/// Load samples averaged for the CPU check; the service ticks every two seconds.
pub(super) const CPU_SAMPLES: usize = 5;

/// Whether one run is too big for the lane.
pub(super) fn over_limit(duration: Duration, peak: Option<u64>, ram_total: u64) -> bool {
    duration > LIGHT_MAX_DURATION
        || peak.is_some_and(|peak| peak > ram_total / LIGHT_MEMORY_DIVISOR)
}

/// The memory a command is expected to need, when its history shows it is light.
pub(super) fn light_peak(history: &[RunSample], ram_total: u64) -> Option<u64> {
    let too_big = history
        .iter()
        .any(|run| over_limit(run.duration, run.peak_rss_bytes, ram_total));
    let measured: Vec<u64> = history
        .iter()
        .filter(|run| run.succeeded)
        .filter_map(|run| run.peak_rss_bytes)
        .collect();
    if too_big || measured.len() < LIGHT_MIN_RUNS {
        return None;
    }
    measured.into_iter().max()
}

/// Memory a running heavy command may still take: up to its past peak, or a fixed reserve
/// when it has none.
pub(super) fn growth(history: &[RunSample], reached: u64, ram_total: u64) -> u64 {
    match history.iter().filter_map(|run| run.peak_rss_bytes).max() {
        Some(peak) => peak.saturating_sub(reached),
        None => ram_total / UNKNOWN_HEAVY_GROWTH_DIVISOR,
    }
}

/// Whether the memory floor still holds after the light command and the growth of the running
/// ones.
pub(super) fn memory_fits(load: &SystemLoad, needed: u64, min_available_percent: u8) -> bool {
    let left = load.ram_available_bytes.saturating_sub(needed);
    load.ram_total_bytes > 0
        && u128::from(left) * 100
            >= u128::from(load.ram_total_bytes) * u128::from(min_available_percent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::OffsetDateTime;

    const GIB: u64 = 1024 * 1024 * 1024;

    fn run(seconds: i64, peak: Option<u64>, succeeded: bool) -> RunSample {
        RunSample {
            at: OffsetDateTime::UNIX_EPOCH,
            duration: Duration::seconds(seconds),
            peak_rss_bytes: peak,
            succeeded,
        }
    }

    fn good() -> RunSample {
        run(90, Some(GIB), true)
    }

    #[test]
    fn three_small_successful_runs_make_a_command_light() {
        let limit = 16 * GIB / LIGHT_MEMORY_DIVISOR;
        let big = run(90, Some(limit), true);
        assert_eq!(light_peak(&[good(), big, good()], 16 * GIB), Some(limit));
        assert_eq!(light_peak(&[good(), good()], 16 * GIB), None);
    }

    #[test]
    fn failed_and_unmeasured_runs_do_not_count() {
        let failed = run(5, Some(GIB), false);
        let unmeasured = run(5, None, true);
        assert_eq!(light_peak(&[good(), good(), failed], 16 * GIB), None);
        assert_eq!(light_peak(&[good(), good(), unmeasured], 16 * GIB), None);
    }

    #[test]
    fn one_run_over_a_limit_makes_it_heavy() {
        let limit = 16 * GIB / LIGHT_MEMORY_DIVISOR;
        for over in [run(181, Some(GIB), false), run(90, Some(limit + 1), true)] {
            assert_eq!(light_peak(&[over, good(), good(), good()], 16 * GIB), None);
        }
    }

    #[test]
    fn growth_uses_the_past_peak_or_a_reserve() {
        let past = [run(400, Some(6 * GIB), true)];
        assert_eq!(growth(&past, 2 * GIB, 16 * GIB), 4 * GIB);
        assert_eq!(growth(&past, 7 * GIB, 16 * GIB), 0);
        assert_eq!(growth(&[], 2 * GIB, 16 * GIB), 2 * GIB);
    }
}
