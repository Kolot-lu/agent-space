//! Heavy-queue requeue and admission helpers (sync, under the state lock).

use super::admission::admit;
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
    let ids: Vec<CommandId> = state.queue.iter().copied().collect();
    for (index, id) in ids.into_iter().enumerate() {
        let position = u32::try_from(index.saturating_add(1)).unwrap_or(u32::MAX);
        let Some(run) = state.runs.get_mut(&id) else {
            continue;
        };
        if !matches!(run.status(), CommandStatus::Queued { .. }) {
            continue;
        }
        let reason = queue_reason(
            admit_reason,
            storage,
            run.project(),
            running,
            state.limits.heavy_cap,
        );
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
    let index = state.queue.iter().position(|id| {
        state
            .runs
            .get(id)
            .is_none_or(|run| !disk_blocks(storage, run.project()))
    })?;
    let id = state.queue.remove(index)?;
    state.starting.insert(id);
    Some(id)
}

pub(super) fn publish_load(
    bus: &dyn EventBus,
    load: SystemLoad,
    running_heavy: u32,
    limits: CommandLimits,
) {
    bus.publish(AppEvent::SystemLoadSampled {
        load,
        running_heavy,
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
