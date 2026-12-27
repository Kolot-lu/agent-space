//! The light lane: one command known to be small may start beside a running heavy one.

mod footprint;
mod history;
mod rules;

use self::footprint::Footprint;
use self::rules::{CPU_SAMPLES, LANE_MAX_CPU_PERCENT};
use super::fair_order::fair_order;
use super::state::State;
use crate::ports::{RunSample, SystemLoad};
use crate::services::StorageService;
use kas_domain::{CommandId, CommandRun, CommandStatus, ProjectId};
use std::collections::{HashMap, HashSet, VecDeque};
use time::OffsetDateTime;

/// What the lane knows about one heavy command.
#[derive(Debug)]
struct Entry {
    project: ProjectId,
    signature: String,
    footprint: Footprint,
    /// Past runs of the same command, newest first.
    history: Vec<RunSample>,
}

/// Lane state kept on the command service.
#[derive(Debug, Default)]
pub(super) struct Lane {
    /// The user's setting, refreshed before each admission.
    pub(super) enabled: bool,
    entries: HashMap<CommandId, Entry>,
    /// Lane runs that turned out heavy. The lane stays closed while one still runs.
    overran: HashSet<CommandId>,
    /// CPU use of the last ticks.
    cpu: VecDeque<u8>,
    /// Memory of the machine at the last tick.
    ram_total: u64,
}

impl Lane {
    /// Takes the load of one tick.
    pub(super) fn sample(&mut self, load: &SystemLoad) {
        self.ram_total = load.ram_total_bytes;
        if self.cpu.len() >= CPU_SAMPLES {
            self.cpu.pop_front();
        }
        self.cpu.push_back(load.cpu_percent);
    }

    pub(super) fn forget(&mut self, id: CommandId) {
        self.entries.remove(&id);
        self.overran.remove(&id);
    }

    /// Whether the CPU had room over the last ticks. Unknown until enough were seen.
    fn cpu_calm(&self) -> bool {
        let total: u32 = self.cpu.iter().map(|cpu| u32::from(*cpu)).sum();
        self.cpu.len() == CPU_SAMPLES
            && total <= LANE_MAX_CPU_PERCENT * u32::try_from(CPU_SAMPLES).unwrap_or(u32::MAX)
    }
}

/// Pops the first queued command in fair order that may run beside the heavy ones, marks it as
/// a lane run and records it in `starting`.
pub(super) fn next_light(
    state: &mut State,
    load: &SystemLoad,
    storage: Option<&StorageService>,
) -> Option<CommandId> {
    // A free heavy slot belongs to the next command in order: if something holds that one
    // back, nothing may pass it here.
    if !state.lane.enabled
        || state.queue.is_empty()
        || state.running_heavy() < state.limits.heavy_cap.max(1)
        || state.running_light() > 0
        || overrun_alive(state)
        || !state.lane.cpu_calm()
    {
        return None;
    }
    let heavy = state.heavy_ids();
    let growth: u64 = heavy
        .iter()
        .map(|id| {
            let history = state
                .lane
                .entries
                .get(id)
                .map_or(&[][..], |entry| &entry.history);
            let reached = state.runs.get(id).and_then(CommandRun::peak_rss_bytes);
            rules::growth(history, reached.unwrap_or(0), load.ram_total_bytes)
        })
        .sum();
    let order = fair_order(&state.queued_waiting(), state.last_admitted_project);
    let id = order.into_iter().find(|id| {
        let Some(entry) = state.lane.entries.get(id) else {
            return false;
        };
        let disk_paused = storage.is_some_and(|storage| storage.disk_paused(entry.project));
        !disk_paused
            && rules::light_peak(&entry.history, load.ram_total_bytes).is_some_and(|peak| {
                rules::memory_fits(
                    load,
                    peak.saturating_add(growth),
                    state.limits.min_ram_available_percent,
                )
            })
            && heavy.iter().all(|other| shares_nothing(state, *id, *other))
    })?;
    state.queue.retain(|queued| *queued != id);
    state.runs.get_mut(&id)?.set_light_lane(true);
    state.starting.insert(id);
    Some(id)
}

/// Whether `id` can start in a heavy slot while the lane run keeps running.
pub(super) fn fits_beside_lane(state: &State, id: CommandId) -> bool {
    state
        .light_ids()
        .into_iter()
        .all(|light| shares_nothing(state, id, light))
}

/// Takes the lane mark off runs that turned out heavy: they finish, and count toward the
/// heavy cap from now on. Returns the changed runs.
pub(super) fn close_overrun(state: &mut State, now: OffsetDateTime) -> Vec<CommandRun> {
    let mut changed = Vec::new();
    let ram_total = state.lane.ram_total;
    for run in state.runs.values_mut() {
        if !run.light_lane() || !matches!(run.status(), CommandStatus::Running { .. }) {
            continue;
        }
        let Some(started) = run.started_at() else {
            continue;
        };
        if rules::over_limit(now - started, run.peak_rss_bytes(), ram_total) {
            run.set_light_lane(false);
            state.lane.overran.insert(run.id());
            changed.push(run.clone());
        }
    }
    changed
}

fn overrun_alive(state: &State) -> bool {
    state.lane.overran.iter().any(|id| {
        state
            .runs
            .get(id)
            .is_some_and(|run| !run.status().is_finished())
    })
}

/// `false` when either command is unknown to the lane: then it cannot be told.
fn shares_nothing(state: &State, one: CommandId, other: CommandId) -> bool {
    match (state.lane.entries.get(&one), state.lane.entries.get(&other)) {
        (Some(one), Some(other)) => one.footprint.separate_from(&other.footprint),
        _ => false,
    }
}
