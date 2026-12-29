//! Changes of a stored agent. Each one runs inside the store
//! ([`crate::ports::AgentRepo::update`]): a load followed by a save would undo whatever was
//! stored in between.

use super::AgentService;
use crate::{AppEvent, AppResult, Deps};
use kas_domain::{Agent, AgentCommand, AgentId, DomainError};

/// Applies `change` to the stored agent and tells listeners.
pub(super) async fn update_agent(
    deps: &Deps,
    id: AgentId,
    change: impl FnOnce(&mut Agent) -> Result<(), DomainError> + Send + 'static,
) -> AppResult<Agent> {
    let agent = deps.agents.update(id, Box::new(change)).await?;
    deps.bus.publish(AppEvent::AgentSaved {
        agent: agent.clone(),
    });
    Ok(agent)
}

impl AgentService {
    /// [`update_agent`] that also keeps the idle clock.
    pub(super) async fn update_agent(
        &self,
        id: AgentId,
        change: impl FnOnce(&mut Agent) -> Result<(), DomainError> + Send + 'static,
    ) -> AppResult<Agent> {
        let saved = update_agent(&self.deps, id, change).await?;
        self.liveness.observe(&saved, self.deps.clock.now());
        Ok(saved)
    }

    /// Stores what starting a session changed. `started` was loaded before the start, so only
    /// that goes into the row as it is now.
    pub(super) async fn save_started(&self, started: &Agent) -> AppResult<Agent> {
        let session = started.session_id().cloned();
        self.update_agent(started.id(), move |agent| {
            agent.apply(AgentCommand::Start)?;
            if let Some(session) = session {
                agent.set_session(session);
            }
            agent.apply(AgentCommand::SessionReady)
        })
        .await
    }
}
