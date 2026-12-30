//! Small helpers for [`super::CommandService`].

use super::CommandService;
use super::cwd::load_agent_opt;
use super::queue::requeue_waiting;
use super::state::LiveProcess;
use super::types::RunCommandRequest;
use crate::{AppResult, ProjectScope};
use kas_domain::CommandId;

pub(super) async fn load_run_agent(
    service: &CommandService,
    req: &RunCommandRequest,
) -> AppResult<Option<kas_domain::Agent>> {
    let agent = load_agent_opt(service.deps.agents.as_ref(), req.agent).await?;
    if let Some(loaded) = &agent {
        ProjectScope::Project(req.project).check_ref(loaded)?;
    }
    Ok(agent)
}

pub(super) fn sample_rss_outside_lock(
    processes: &[(CommandId, LiveProcess)],
) -> Vec<(CommandId, u64)> {
    let mut updates = Vec::new();
    for (id, process) in processes {
        if let Some(bytes) = process.tree_rss_bytes() {
            updates.push((*id, bytes));
        }
    }
    updates
}

impl CommandService {
    /// Refreshes the limits and moves waiting runs whose load condition cleared.
    pub(super) fn requeue_waiting_now(&self) {
        let load = self.deps.monitor.sample();
        let now = self.deps.clock.now();
        self.refresh_limits();
        let mut state = self.lock_state();
        requeue_waiting(
            &mut state,
            &load,
            now,
            self.deps.bus.as_ref(),
            self.deps.storage.as_deref(),
        );
    }
}
