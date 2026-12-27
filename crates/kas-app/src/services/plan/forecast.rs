//! History sampling and remaining-work inputs for the plan forecast.

use super::service::{PlanService, PlanSnapshot, UNSET_ESTIMATE_HOURS};
use crate::AppResult;
use kas_domain::{
    AgentId, DurationSample, Estimate, Forecast, PhaseId, ProjectId, ProviderId, RemainingTask,
    Task, TaskStatus, forecast,
};
use std::collections::{HashMap, HashSet};
use time::{OffsetDateTime, UtcOffset};

/// Monte Carlo runs per forecast.
const FORECAST_RUNS: u32 = 2000;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

/// Loaded history, providers and the day seed for one project read.
pub(super) struct ForecastInputs {
    history: Vec<DurationSample>,
    providers: HashMap<AgentId, ProviderId>,
    seed: u64,
}

/// Distinct roles among remaining tasks, at least one worker.
#[must_use]
pub(super) fn forecast_workers(remaining: &[RemainingTask]) -> u32 {
    let mut roles = HashSet::new();
    for task in remaining {
        roles.insert(task.role.clone());
    }
    u32::try_from(roles.len()).unwrap_or(u32::MAX).max(1)
}

/// Stable seed from project id and the UTC calendar day. FNV-1a, not `DefaultHasher`.
#[must_use]
pub(super) fn forecast_seed(project: ProjectId, now: OffsetDateTime) -> u64 {
    let utc = now.to_offset(UtcOffset::UTC);
    let mut hash = FNV_OFFSET;
    hash = fnv_bytes(hash, project.as_uuid().as_bytes());
    hash = fnv_bytes(hash, utc.year().to_le_bytes().as_slice());
    hash = fnv_byte(hash, u8::from(utc.month()));
    fnv_byte(hash, utc.day())
}

/// Forecast for remaining tasks of one phase.
#[must_use]
pub(super) fn phase_forecast(
    snap: &PlanSnapshot,
    inputs: &ForecastInputs,
    phase: PhaseId,
) -> Forecast {
    run_forecast(
        &remaining_tasks(snap, inputs, Some(phase)),
        &inputs.history,
        inputs.seed,
    )
}

/// Forecast for every not-done task of the project, phase or not.
#[must_use]
pub(super) fn product_forecast(snap: &PlanSnapshot, inputs: &ForecastInputs) -> Forecast {
    run_forecast(
        &remaining_tasks(snap, inputs, None),
        &inputs.history,
        inputs.seed,
    )
}

pub(super) async fn load_inputs(
    service: &PlanService,
    project: ProjectId,
    snap: &PlanSnapshot,
) -> AppResult<ForecastInputs> {
    let agents = service.deps.agents.list_all_by_project(project).await?;
    let mut providers = HashMap::new();
    for agent in agents {
        providers.insert(agent.id(), agent.model().provider.clone());
    }
    Ok(ForecastInputs {
        history: history_samples(snap, &providers),
        providers,
        seed: forecast_seed(project, service.deps.clock.now()),
    })
}

fn run_forecast(remaining: &[RemainingTask], history: &[DurationSample], seed: u64) -> Forecast {
    forecast(
        remaining,
        history,
        forecast_workers(remaining),
        FORECAST_RUNS,
        seed,
    )
}

/// Not-done tasks of `phase`, or of the whole product when `phase` is `None`.
fn remaining_tasks(
    snap: &PlanSnapshot,
    inputs: &ForecastInputs,
    phase: Option<PhaseId>,
) -> Vec<RemainingTask> {
    let mut tasks: Vec<&Task> = snap
        .tasks
        .iter()
        .filter(|task| !matches!(task.status(), TaskStatus::Done | TaskStatus::Cancelled))
        .filter(|task| phase.is_none_or(|id| task.phase_id() == Some(id)))
        .collect();
    tasks.sort_by_key(|task| task.id());
    tasks
        .into_iter()
        .map(|task| RemainingTask {
            id: task.id(),
            role: task.role().clone(),
            provider: task_provider(task, &inputs.providers),
            estimate_hours: task
                .estimate()
                .as_ref()
                .map_or(UNSET_ESTIMATE_HOURS, Estimate::hours),
            depends_on: task.depends_on().to_vec(),
        })
        .collect()
}

fn history_samples(
    snap: &PlanSnapshot,
    providers: &HashMap<AgentId, ProviderId>,
) -> Vec<DurationSample> {
    let mut done: Vec<&Task> = snap
        .tasks
        .iter()
        .filter(|task| matches!(task.status(), TaskStatus::Done))
        .collect();
    done.sort_by_key(|task| task.id());
    done.into_iter()
        .filter_map(|task| history_sample(task, providers))
        .collect()
}

fn history_sample(task: &Task, providers: &HashMap<AgentId, ProviderId>) -> Option<DurationSample> {
    let estimate_hours = task.estimate()?.hours();
    let actual_hours = actual_hours(task)?;
    Some(DurationSample {
        role: task.role().clone(),
        provider: task_provider(task, providers),
        estimate_hours,
        actual_hours,
    })
}

fn actual_hours(task: &Task) -> Option<f64> {
    let active = task.time_active();
    if !active.is_zero() {
        return Some(active.as_secs_f64() / 3600.0);
    }
    let start = task.started_at()?;
    let end = task.finished_at()?;
    if end < start {
        return None;
    }
    Some((end - start).as_seconds_f64() / 3600.0)
}

fn task_provider(task: &Task, providers: &HashMap<AgentId, ProviderId>) -> Option<ProviderId> {
    task.assignee().and_then(|id| providers.get(&id).cloned())
}

fn fnv_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash = fnv_byte(hash, *byte);
    }
    hash
}

fn fnv_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}
