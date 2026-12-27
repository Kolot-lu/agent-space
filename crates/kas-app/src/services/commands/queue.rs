//! Heavy-queue requeue and admission helpers (sync, under the state lock).

use super::admission::admit;
use super::fair_order::{fair_order, first_ready};
use super::lane::fits_beside_lane;
use super::state::State;
use crate::AppEvent;
use crate::EventBus;
use crate::ports::CommandLimits;
use crate::ports::SystemLoad;
use crate::services::StorageService;
use kas_domain::{CommandId, CommandStatus, CommandStep, QueueReason};
use time::OffsetDateTime;

/// Recomputes queue positions/reasons from the current head admission outcome.
pub(super) fn requeue_waiting(
    state: &mut State,
    load: &SystemLoad,
    now: OffsetDateTime,
    bus: &dyn EventBus,
    storage: Option<&StorageService>,
) {
    let running = state.running_heavy();
    let admit_reason = admit(load, running, &state.limits).err();
    let cap = state.limits.heavy_cap;
    // With a free slot only the lane run can be what a command waits for.
    let light = state.running_light();
    let ids = fair_order(&state.queued_waiting(), state.last_admitted_project);
    for (index, id) in ids.into_iter().enumerate() {
        let position = u32::try_from(index.saturating_add(1)).unwrap_or(u32::MAX);
        let Some(run) = state.runs.get_mut(&id) else {
            continue;
        };
        if !matches!(run.status(), CommandStatus::Queued { .. }) {
            continue;
        }
        let reason = queue_reason(admit_reason, storage, run.project(), running + light, cap);
        if let Ok(()) = run.apply(CommandStep::Requeue { position, reason }, now) {
            bus.publish(AppEvent::CommandSaved { run: run.clone() });
        }
    }
}

/// Pops the next heavy id that `admit` allows and records it in `starting` (counts toward the cap).
pub(super) fn next_admitted(
    state: &mut State,
    load: &SystemLoad,
    storage: Option<&StorageService>,
) -> Option<CommandId> {
    if state.queue.is_empty() {
        return None;
    }
    let running = state.running_heavy();
    admit(load, running, &state.limits).ok()?;
    let queued = state.queued_waiting();
    let order = fair_order(&queued, state.last_admitted_project);
    let id = first_ready(&order, &queued, |project| disk_blocks(storage, project))?;
    // It waits rather than let the next one pass: the lane run is short.
    if !fits_beside_lane(state, id) {
        return None;
    }
    state.queue.retain(|queued_id| *queued_id != id);
    if let Some(run) = state.runs.get(&id) {
        state.last_admitted_project = Some(run.project());
    }
    state.starting.insert(id);
    Some(id)
}

pub(super) fn publish_load(
    bus: &dyn EventBus,
    load: SystemLoad,
    (running_heavy, running_light): (u32, u32),
    limits: CommandLimits,
) {
    bus.publish(AppEvent::SystemLoadSampled {
        load,
        running_heavy,
        running_light,
        limits,
    });
}

fn queue_reason(
    admit_reason: Option<QueueReason>,
    storage: Option<&StorageService>,
    project: kas_domain::ProjectId,
    running: u32,
    cap: u32,
) -> QueueReason {
    if let Some(reason) = admit_reason {
        return reason;
    }
    if let Some(storage) = storage
        && storage.disk_paused(project)
    {
        return QueueReason::Disk {
            free_percent: storage.disk_free_percent(project),
        };
    }
    QueueReason::HeavyCap { running, cap }
}

fn disk_blocks(storage: Option<&StorageService>, project: kas_domain::ProjectId) -> bool {
    storage.is_some_and(|storage| storage.disk_paused(project))
}
