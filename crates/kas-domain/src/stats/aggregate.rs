//! Group attributed task samples into rows and at most one hint per role.

use crate::{ProviderId, RoleName, TaskSize};
use std::collections::BTreeMap;
use std::time::Duration;

/// Minimum finished tasks on both models before a hint is considered.
pub const HINT_MIN_TASKS: u32 = 5;
/// Suggested model may use at most this share of the current model's tokens per task.
pub const HINT_TOKEN_RATIO: f64 = 0.70;
/// Suggested first-pass percent may be at most this many points below the current model.
pub const HINT_FIRST_PASS_GAP: f64 = 5.0;

/// One Done task after attribution.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskSample {
    /// Provider of the attributed model.
    pub provider: ProviderId,
    /// Model id as launched.
    pub model: String,
    /// Role of the attributed ledger rows.
    pub role: RoleName,
    /// Send-back notes counted for the task.
    pub send_backs: u32,
    /// Active work time attributed to the task.
    pub active: Duration,
    /// Whether active time used the wall-clock fallback.
    pub active_estimated: bool,
    /// Size bucket, if the task has an estimate.
    pub size: Option<TaskSize>,
    /// Tokens billed on the task.
    pub tokens: u64,
}

/// Average active time per size bucket. `None` where no task landed in the bucket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeDurations {
    /// Average active time of small tasks.
    pub s: Option<Duration>,
    /// Average active time of medium tasks.
    pub m: Option<Duration>,
    /// Average active time of large tasks.
    pub l: Option<Duration>,
}

/// Aggregated stats for one (provider, model, role).
#[derive(Debug, Clone, PartialEq)]
pub struct ModelStatsRow {
    /// Provider of the launched model.
    pub provider: ProviderId,
    /// Model id as launched.
    pub model: String,
    /// Role of the attributed tasks.
    pub role: RoleName,
    /// Finished tasks in the row.
    pub tasks: u32,
    /// Share of tasks with zero send-backs, 0–100.
    pub first_pass_percent: f64,
    /// Mean send-backs per task.
    pub rework_avg: f64,
    /// Mean active time per size bucket.
    pub active_avg: SizeDurations,
    /// True when any task in the row used the wall-clock fallback.
    pub active_estimated: bool,
    /// Rounded mean tokens per task.
    pub tokens_per_task: u64,
}

/// Suggestion to switch a role to another model.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelHint {
    /// Role the hint applies to.
    pub role: RoleName,
    /// Suggested (provider, model).
    pub suggested: (ProviderId, String),
    /// Role's current (provider, model) from settings.
    pub current: (ProviderId, String),
    /// Tokens per task of (suggested, current).
    pub tokens_per_task: (u64, u64),
    /// First-pass percent of (suggested, current).
    pub first_pass: (f64, f64),
}

/// Rows, hints and the count of Done tasks with no ledger rows.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelStats {
    /// Rows sorted by role, then tasks descending.
    pub rows: Vec<ModelStatsRow>,
    /// At most one hint per role.
    pub hints: Vec<ModelHint>,
    /// Done tasks in the window that had no ledger rows.
    pub unattributed: u32,
}

/// Groups samples by (provider, model, role) and derives rows and hints.
#[must_use]
pub fn aggregate(
    samples: &[TaskSample],
    current: &dyn Fn(&RoleName) -> Option<(ProviderId, String)>,
) -> ModelStats {
    let mut groups: BTreeMap<(String, String, String), Vec<&TaskSample>> = BTreeMap::new();
    for sample in samples {
        groups
            .entry((
                sample.role.as_str().to_owned(),
                sample.provider.as_str().to_owned(),
                sample.model.clone(),
            ))
            .or_default()
            .push(sample);
    }
    let mut rows: Vec<ModelStatsRow> = groups
        .into_values()
        .filter_map(|samples| row_of(&samples))
        .collect();
    rows.sort_by(|left, right| {
        left.role
            .cmp(&right.role)
            .then(right.tasks.cmp(&left.tasks))
            .then(left.provider.as_str().cmp(right.provider.as_str()))
            .then(left.model.cmp(&right.model))
    });
    let hints = hints_for(&rows, current);
    ModelStats {
        rows,
        hints,
        unattributed: 0,
    }
}

fn row_of(samples: &[&TaskSample]) -> Option<ModelStatsRow> {
    let first = samples.first().copied()?;
    let tasks = u32::try_from(samples.len()).unwrap_or(u32::MAX);
    let first_pass = samples
        .iter()
        .filter(|sample| sample.send_backs == 0)
        .count();
    let send_backs: u32 = samples
        .iter()
        .map(|sample| sample.send_backs)
        .fold(0_u32, u32::saturating_add);
    let tokens: u64 = samples
        .iter()
        .map(|sample| sample.tokens)
        .fold(0_u64, u64::saturating_add);
    Some(ModelStatsRow {
        provider: first.provider.clone(),
        model: first.model.clone(),
        role: first.role.clone(),
        tasks,
        first_pass_percent: percent(first_pass, samples.len()),
        rework_avg: mean(u64::from(send_backs), samples.len()),
        active_avg: SizeDurations {
            s: avg_active(samples, TaskSize::S),
            m: avg_active(samples, TaskSize::M),
            l: avg_active(samples, TaskSize::L),
        },
        active_estimated: samples.iter().any(|sample| sample.active_estimated),
        tokens_per_task: rounded_mean(tokens, samples.len()),
    })
}

fn avg_active(samples: &[&TaskSample], size: TaskSize) -> Option<Duration> {
    let matched: Vec<Duration> = samples
        .iter()
        .filter(|sample| sample.size == Some(size))
        .map(|sample| sample.active)
        .collect();
    if matched.is_empty() {
        return None;
    }
    let total: Duration = matched
        .iter()
        .copied()
        .fold(Duration::ZERO, Duration::saturating_add);
    Some(total / u32::try_from(matched.len()).unwrap_or(1))
}

fn hints_for(
    rows: &[ModelStatsRow],
    current: &dyn Fn(&RoleName) -> Option<(ProviderId, String)>,
) -> Vec<ModelHint> {
    let mut roles: Vec<RoleName> = rows.iter().map(|row| row.role.clone()).collect();
    roles.sort();
    roles.dedup();
    let mut hints = Vec::new();
    for role in roles {
        if let Some(hint) = hint_for_role(rows, &role, current) {
            hints.push(hint);
        }
    }
    hints
}

fn hint_for_role(
    rows: &[ModelStatsRow],
    role: &RoleName,
    current: &dyn Fn(&RoleName) -> Option<(ProviderId, String)>,
) -> Option<ModelHint> {
    let (provider, model) = current(role)?;
    let current_row = rows
        .iter()
        .find(|row| row.role == *role && row.provider == provider && row.model == model)?;
    let mut best: Option<&ModelStatsRow> = None;
    for row in rows.iter().filter(|row| row.role == *role) {
        if row.provider == provider && row.model == model {
            continue;
        }
        if !qualifies(current_row, row) {
            continue;
        }
        match best {
            Some(prev) if row.tokens_per_task >= prev.tokens_per_task => {}
            _ => best = Some(row),
        }
    }
    let suggested = best?;
    Some(ModelHint {
        role: role.clone(),
        suggested: (suggested.provider.clone(), suggested.model.clone()),
        current: (provider, model),
        tokens_per_task: (suggested.tokens_per_task, current_row.tokens_per_task),
        first_pass: (suggested.first_pass_percent, current_row.first_pass_percent),
    })
}

fn qualifies(current: &ModelStatsRow, other: &ModelStatsRow) -> bool {
    current.tasks >= HINT_MIN_TASKS
        && other.tasks >= HINT_MIN_TASKS
        && current.tokens_per_task > 0
        && within_token_ratio(other.tokens_per_task, current.tokens_per_task)
        && other.first_pass_percent + HINT_FIRST_PASS_GAP >= current.first_pass_percent
}

fn within_token_ratio(other: u64, current: u64) -> bool {
    u128::from(other).saturating_mul(100) <= u128::from(current).saturating_mul(70)
}

fn percent(part: usize, total: usize) -> f64 {
    crate::token_percent(count_u64(part), count_u64(total))
}

fn mean(sum: u64, total: usize) -> f64 {
    crate::token_percent(sum, count_u64(total)) / 100.0
}

fn rounded_mean(sum: u64, total: usize) -> u64 {
    let Ok(n) = u64::try_from(total) else {
        return 0;
    };
    sum.saturating_add(n / 2).checked_div(n).unwrap_or(0)
}

fn count_u64(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}
