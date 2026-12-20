//! Device-wide stop helpers for panic: `stop_all` and `active_by_project`.

use super::CommandService;
use crate::AppError;
use kas_domain::{CommandId, CommandOrigin, CommandRun, CommandStatus, Killer, ProjectId};
use std::collections::BTreeMap;

/// What [`CommandService::stop_all`] did.
#[derive(Debug, Clone)]
pub struct StopAllCommands {
    /// Queued runs cancelled before start.
    pub cancelled: Vec<CommandRun>,
    /// Running runs killed.
    pub killed: Vec<CommandRun>,
    /// Per-run failures that did not stop the rest.
    pub failures: Vec<(CommandId, String)>,
}

/// Origins panic / stop-all may cancel or kill (never [`CommandOrigin::Observed`]).
pub(crate) fn is_stoppable_origin(origin: CommandOrigin) -> bool {
    matches!(
        origin,
        CommandOrigin::RunCommand | CommandOrigin::AcpTerminal
    )
}

impl CommandService {
    /// Cancels every queued run, then kills every running one (origins RunCommand/AcpTerminal).
    ///
    /// A run that finishes on its own while we kill it is not recorded as a failure.
    pub async fn stop_all(&self, by: Killer, reason: String) -> StopAllCommands {
        let (queued, running) = self.collect_stoppable_ids();
        let mut cancelled = Vec::new();
        let mut killed = Vec::new();
        let mut failures = Vec::new();
        for id in queued {
            match self.cancel(self.scope_of(id), id, by.clone()) {
                Ok(run) => cancelled.push(run),
                Err(err) => push_stop_failure(&mut failures, self, id, &err),
            }
        }
        for id in running {
            match self
                .kill(self.scope_of(id), id, by.clone(), reason.clone())
                .await
            {
                Ok(run) if matches!(run.status(), CommandStatus::Killed { .. }) => {
                    killed.push(run);
                }
                Ok(_) => {}
                Err(err) => push_stop_failure(&mut failures, self, id, &err),
            }
        }
        StopAllCommands {
            cancelled,
            killed,
            failures,
        }
    }

    /// Counts for the confirm dialog: (running incl. starting, queued) per project.
    #[must_use]
    pub fn active_by_project(&self) -> Vec<(ProjectId, u32 /*running*/, u32 /*queued*/)> {
        let state = self.lock_state();
        let mut by_project: BTreeMap<ProjectId, (u32, u32)> = BTreeMap::new();
        for run in state.runs.values() {
            if !is_stoppable_origin(run.origin()) {
                continue;
            }
            let entry = by_project.entry(run.project()).or_insert((0, 0));
            match run.status() {
                CommandStatus::Queued { .. } if state.starting.contains(&run.id()) => {
                    entry.0 = entry.0.saturating_add(1);
                }
                CommandStatus::Queued { .. } => entry.1 = entry.1.saturating_add(1),
                CommandStatus::Running { .. } => entry.0 = entry.0.saturating_add(1),
                _ => {}
            }
        }
        by_project
            .into_iter()
            .map(|(project, (running, queued))| (project, running, queued))
            .collect()
    }

    fn collect_stoppable_ids(&self) -> (Vec<CommandId>, Vec<CommandId>) {
        let state = self.lock_state();
        let mut queued = Vec::new();
        let mut running = Vec::new();
        for run in state.runs.values() {
            if !is_stoppable_origin(run.origin()) {
                continue;
            }
            match run.status() {
                CommandStatus::Queued { .. } => queued.push(run.id()),
                CommandStatus::Running { .. } => running.push(run.id()),
                _ => {}
            }
        }
        (queued, running)
    }
}

fn push_stop_failure(
    failures: &mut Vec<(CommandId, String)>,
    service: &CommandService,
    id: CommandId,
    err: &AppError,
) {
    if service
        .get(service.scope_of(id), id)
        .is_ok_and(|run| run.status().is_finished())
    {
        return;
    }
    failures.push((id, err.to_string()));
}

#[cfg(test)]
mod tests {
    use super::is_stoppable_origin;
    use kas_domain::CommandOrigin;

    #[test]
    fn stoppable_origins_skip_observed() {
        assert!(is_stoppable_origin(CommandOrigin::RunCommand));
        assert!(is_stoppable_origin(CommandOrigin::AcpTerminal));
        assert!(!is_stoppable_origin(CommandOrigin::Observed));
    }
}
