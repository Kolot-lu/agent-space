//! Small helpers for [`super::CommandService`].

use super::CommandService;
use super::cwd::load_agent_opt;
use super::state::State;
use super::types::RunCommandRequest;
use crate::{AppResult, ProjectScope};
use kas_domain::{CommandRun, ProjectId};
use std::collections::HashSet;

pub(super) fn projects_with_running_heavy(state: &State) -> HashSet<ProjectId> {
    state
        .running_heavy_for_guard()
        .into_iter()
        .filter_map(|(id, _)| state.runs.get(&id).map(CommandRun::project))
        .collect()
}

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
