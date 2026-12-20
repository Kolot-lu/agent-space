//! Duration forecast: Monte Carlo over historical actual/estimate ratios.

mod rng;
mod sample;
mod schedule;

use crate::{ProviderId, RoleName, TaskId};
use rng::Rng;
use sample::{ratio_bucket, usable_samples};
use schedule::makespan;
use serde::{Deserialize, Serialize};

/// One finished-task duration used as a forecast sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DurationSample {
    /// Role that owned the finished task.
    pub role: RoleName,
    /// Provider that ran the task, if known.
    pub provider: Option<ProviderId>,
    /// Estimated hours at planning time.
    pub estimate_hours: f64,
    /// Observed hours (active time, or wall time when active time is zero).
    pub actual_hours: f64,
}

/// One remaining task in a forecast schedule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemainingTask {
    /// Task identifier.
    pub id: TaskId,
    /// Role that will own the work.
    pub role: RoleName,
    /// Provider expected to run the task, if known.
    pub provider: Option<ProviderId>,
    /// Estimated hours.
    pub estimate_hours: f64,
    /// Tasks that must finish first. Ids outside the remaining set are ignored.
    pub depends_on: Vec<TaskId>,
}

/// How much history the forecast is based on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// Fewer than 10 usable samples.
    Low,
    /// At least 10 and fewer than 30 usable samples.
    Medium,
    /// At least 30 usable samples.
    High,
}

/// Monte Carlo duration forecast in agent working hours.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Forecast {
    /// Median makespan.
    pub p50_hours: f64,
    /// 85th-percentile makespan.
    pub p85_hours: f64,
    /// Usable history samples that fed the forecast.
    pub samples: u32,
    /// Confidence derived from `samples`.
    pub confidence: Confidence,
}

/// Monte Carlo P50/P85 remaining hours for `remaining`.
///
/// Each run draws a clamped actual/estimate ratio per task (same role and
/// provider with at least five samples, else same role, else all samples, else
/// 1.0), then list-schedules the tasks on `workers` slots (`0` counts as `1`).
/// Empty `remaining` or `runs == 0` yields `0`/`0`.
///
/// A dependency cycle cannot hang the scheduler: when no remaining task is
/// ready and none is running, the unfinished task that appears first in
/// `remaining` starts and its still-open dependencies are ignored for that
/// start. The same input and `seed` always produce the same output.
#[must_use]
pub fn forecast(
    remaining: &[RemainingTask],
    history: &[DurationSample],
    workers: u32,
    runs: u32,
    seed: u64,
) -> Forecast {
    let usable = usable_samples(history);
    let samples = u32::try_from(usable.len()).unwrap_or(u32::MAX);
    let confidence = confidence_of(samples);
    if remaining.is_empty() || runs == 0 {
        return Forecast {
            p50_hours: 0.0,
            p85_hours: 0.0,
            samples,
            confidence,
        };
    }
    let buckets: Vec<Vec<f64>> = remaining
        .iter()
        .map(|task| ratio_bucket(task, &usable))
        .collect();
    let mut rng = Rng::new(seed);
    let run_count = usize::try_from(runs).unwrap_or(usize::MAX);
    let mut makespans = Vec::with_capacity(run_count);
    for _ in 0..run_count {
        let durations = draw_durations(remaining, &buckets, &mut rng);
        makespans.push(makespan(remaining, &durations, workers));
    }
    makespans.sort_by(f64::total_cmp);
    Forecast {
        p50_hours: nearest_rank(&makespans, 50),
        p85_hours: nearest_rank(&makespans, 85),
        samples,
        confidence,
    }
}

fn draw_durations(remaining: &[RemainingTask], buckets: &[Vec<f64>], rng: &mut Rng) -> Vec<f64> {
    remaining
        .iter()
        .enumerate()
        .map(|(index, task)| {
            let fallback = [1.0];
            let bucket = buckets.get(index).map_or(&fallback[..], Vec::as_slice);
            let ratio = bucket.get(rng.index(bucket.len())).copied().unwrap_or(1.0);
            task.estimate_hours.max(0.0) * ratio
        })
        .collect()
}

fn nearest_rank(sorted: &[f64], percentile: u32) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return 0.0;
    }
    let scaled = usize::try_from(percentile).unwrap_or(0).saturating_mul(n);
    let rank = scaled.div_ceil(100).clamp(1, n);
    sorted.get(rank - 1).copied().unwrap_or(0.0)
}

fn confidence_of(samples: u32) -> Confidence {
    if samples < 10 {
        Confidence::Low
    } else if samples < 30 {
        Confidence::Medium
    } else {
        Confidence::High
    }
}
