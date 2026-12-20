//! Active turn duration recorded onto the assignee's in-progress task.

use super::lock;
use crate::Deps;
use kas_domain::{AgentId, TaskStatus};
use std::sync::Mutex;
use std::time::Duration;
use time::OffsetDateTime;

/// Remembers when the current turn started (first event after the previous finish).
pub(super) struct TurnClock {
    started: Mutex<Option<OffsetDateTime>>,
}

impl TurnClock {
    pub(super) fn new() -> Self {
        Self {
            started: Mutex::new(None),
        }
    }

    /// Marks the turn start on the first event of the turn.
    pub(super) fn note_event(&self, now: OffsetDateTime) {
        let mut started = lock(&self.started);
        if started.is_none() {
            *started = Some(now);
        }
    }

    /// Ends the turn and returns the active duration, if a start was recorded.
    pub(super) fn finish(&self, now: OffsetDateTime) -> Option<Duration> {
        let start = lock(&self.started).take()?;
        Some(active_duration(start, now))
    }
}

/// Adds `active` to the assignee's current in-progress task and saves it.
pub(super) async fn add_assignee_active_time(deps: &Deps, agent: AgentId, active: Duration) {
    let Ok(agent_row) = deps.agents.get(agent).await else {
        return;
    };
    let Some(agent_row) = agent_row else {
        return;
    };
    let Ok(tasks) = deps.tasks.list_by_project(agent_row.project_id()).await else {
        return;
    };
    let Some(mut task) = tasks.into_iter().find(|task| {
        task.assignee() == Some(agent) && matches!(task.status(), TaskStatus::InProgress)
    }) else {
        return;
    };
    task.add_active_time(active);
    if let Err(err) = crate::services::lookup::save_task(deps, task).await {
        tracing::warn!(%agent, %err, "could not record active turn time");
    }
}

fn active_duration(start: OffsetDateTime, now: OffsetDateTime) -> Duration {
    let delta = now - start;
    if delta.is_negative() {
        return Duration::ZERO;
    }
    let secs = u64::try_from(delta.whole_seconds()).unwrap_or(0);
    let nanos = u32::try_from(delta.subsec_nanoseconds()).unwrap_or(0);
    Duration::new(secs, nanos)
}
