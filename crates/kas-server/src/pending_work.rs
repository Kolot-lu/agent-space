//! Work a shutdown would stop or lose: working agents, queued starts, provider-limit waits,
//! running or queued commands, active merges and an update being installed. One count serves
//! the idle exit, the refusal of a plain `Shutdown`, and the app's quit question.

use kas_app::{
    AgentService, AppResult, CommandService, Deps, MergeQueueService, UpdatePhase, UpdateService,
    is_busy_status,
};
use kas_domain::{AgentStatus, MergeEntry};
use std::sync::Arc;

/// Counts of pending work.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct WorkCounts {
    pub(crate) working_agents: u32,
    pub(crate) queued_starts: u32,
    pub(crate) waiting_for_limit: u32,
    pub(crate) commands: u32,
    pub(crate) merges: u32,
    /// An update drains agents or is being installed.
    pub(crate) updating: bool,
}

impl WorkCounts {
    pub(crate) const fn is_empty(&self) -> bool {
        self.working_agents == 0
            && self.queued_starts == 0
            && self.waiting_for_limit == 0
            && self.commands == 0
            && self.merges == 0
            && !self.updating
    }
}

/// Reads the pending work from the services that own it.
#[derive(Clone)]
pub(crate) struct WorkProbe {
    deps: Deps,
    agents: Arc<AgentService>,
    commands: Arc<CommandService>,
    merge_queue: Arc<MergeQueueService>,
    update: Arc<UpdateService>,
}

impl WorkProbe {
    pub(crate) fn new(
        deps: Deps,
        agents: Arc<AgentService>,
        commands: Arc<CommandService>,
        merge_queue: Arc<MergeQueueService>,
        update: Arc<UpdateService>,
    ) -> Self {
        Self {
            deps,
            agents,
            commands,
            merge_queue,
            update,
        }
    }

    /// Counts everything pending on this device.
    pub(crate) async fn count(&self) -> AppResult<WorkCounts> {
        let mut counts = WorkCounts {
            queued_starts: saturate(self.agents.slots_snapshot().2.len()),
            commands: self
                .commands
                .active_by_project()
                .iter()
                .map(|(_, running, queued)| running + queued)
                .sum(),
            updating: matches!(
                self.update.status().phase,
                UpdatePhase::Draining | UpdatePhase::Applying
            ),
            ..WorkCounts::default()
        };
        for project in self.deps.projects.list().await? {
            for agent in self.deps.agents.list_by_project(project.id()).await? {
                if is_busy_status(agent.status()) {
                    counts.working_agents += 1;
                } else if matches!(agent.status(), AgentStatus::WaitingLimit { .. }) {
                    counts.waiting_for_limit += 1;
                }
            }
            let merges = self.merge_queue.list(project.id()).await?;
            counts.merges += saturate(merges.iter().filter(|m| MergeEntry::is_active(m)).count());
        }
        Ok(counts)
    }

    /// True when anything is pending; an unreadable state counts as pending, so the daemon
    /// never stops on a storage error.
    pub(crate) async fn any(&self) -> bool {
        match self.count().await {
            Ok(counts) => !counts.is_empty(),
            Err(err) => {
                tracing::warn!(error = %err, "pending work check failed");
                true
            }
        }
    }
}

fn saturate(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_are_empty_only_without_any_work() {
        assert!(WorkCounts::default().is_empty());
        for counts in [
            WorkCounts {
                working_agents: 1,
                ..WorkCounts::default()
            },
            WorkCounts {
                queued_starts: 1,
                ..WorkCounts::default()
            },
            WorkCounts {
                waiting_for_limit: 1,
                ..WorkCounts::default()
            },
            WorkCounts {
                commands: 1,
                ..WorkCounts::default()
            },
            WorkCounts {
                merges: 1,
                ..WorkCounts::default()
            },
            WorkCounts {
                updating: true,
                ..WorkCounts::default()
            },
        ] {
            assert!(!counts.is_empty(), "{counts:?}");
        }
    }
}
