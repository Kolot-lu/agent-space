//! Heavy-queue requeue and admission helpers (sync, under the state lock).

use super::admission::admit;
use super::state::State;
use crate::AppEvent;
use crate::EventBus;
use crate::ports::CommandLimits;
use crate::ports::SystemLoad;
use kas_domain::{CommandId, CommandStatus, CommandStep, QueueReason};
use time::OffsetDateTime;

/// Recomputes queue positions/reasons from the current head admission outcome.
pub(super) fn requeue_waiting(
    state: &mut State,
    load: &SystemLoad,
    now: OffsetDateTime,
    bus: &dyn EventBus,
) {
    let running = state.running_heavy();
    let reason = match admit(load, running, &state.limits) {
        Ok(()) => QueueReason::HeavyCap {
            running,
            cap: state.limits.heavy_cap,
        },
        Err(reason) => reason,
    };
    let ids: Vec<CommandId> = state.queue.iter().copied().collect();
    for (index, id) in ids.into_iter().enumerate() {
        let position = u32::try_from(index.saturating_add(1)).unwrap_or(u32::MAX);
        let Some(run) = state.runs.get_mut(&id) else {
            continue;
        };
        if !matches!(run.status(), CommandStatus::Queued { .. }) {
            continue;
        }
        if let Ok(()) = run.apply(CommandStep::Requeue { position, reason }, now) {
            bus.publish(AppEvent::CommandSaved { run: run.clone() });
        }
    }
}

/// Pops the next heavy id that `admit` allows and records it in `starting` (counts toward the cap).
pub(super) fn next_admitted(state: &mut State, load: &SystemLoad) -> Option<CommandId> {
    if state.queue.is_empty() {
        return None;
    }
    let running = state.running_heavy();
    admit(load, running, &state.limits).ok()?;
    let id = state.queue.pop_front()?;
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
