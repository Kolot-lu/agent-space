//! History filtering, ratio fallback and clamping.

use super::{DurationSample, RemainingTask};

const RATIO_MIN: f64 = 0.1;
const RATIO_MAX: f64 = 10.0;
const MIN_BUCKET: usize = 5;

/// Samples that can produce a finite ratio.
pub(super) fn usable_samples(history: &[DurationSample]) -> Vec<&DurationSample> {
    history
        .iter()
        .filter(|sample| {
            sample.estimate_hours.is_finite()
                && sample.estimate_hours > 0.0
                && sample.actual_hours.is_finite()
                && sample.actual_hours >= 0.0
        })
        .collect()
}

/// Clamped `actual / estimate` ratios for `task`, following the fallback chain.
pub(super) fn ratio_bucket(task: &RemainingTask, usable: &[&DurationSample]) -> Vec<f64> {
    let same_role_provider: Vec<f64> = usable
        .iter()
        .copied()
        .filter(|sample| sample.role == task.role && sample.provider == task.provider)
        .map(clamped_ratio)
        .collect();
    if same_role_provider.len() >= MIN_BUCKET {
        return same_role_provider;
    }
    let same_role: Vec<f64> = usable
        .iter()
        .copied()
        .filter(|sample| sample.role == task.role)
        .map(clamped_ratio)
        .collect();
    if same_role.len() >= MIN_BUCKET {
        return same_role;
    }
    if usable.is_empty() {
        return vec![1.0];
    }
    usable.iter().copied().map(clamped_ratio).collect()
}

fn clamped_ratio(sample: &DurationSample) -> f64 {
    (sample.actual_hours / sample.estimate_hours).clamp(RATIO_MIN, RATIO_MAX)
}
