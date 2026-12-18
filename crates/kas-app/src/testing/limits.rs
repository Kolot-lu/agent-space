//! Shared limit-service helpers for harnesses and integration tests.

use crate::ports::AgentRepo;
use crate::{AgentService, AppError, AppResult, Deps, LimitService, MailboxService};
use kas_domain::{Agent, AgentCommand, AgentId, AgentStatus};
use std::sync::Arc;
use time::{OffsetDateTime, UtcOffset};

/// Builds a [`LimitService`] with UTC offset for test harnesses.
#[must_use]
pub fn utc_limit_service(
    deps: Deps,
    agents: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
) -> Arc<LimitService> {
    LimitService::new(deps, agents, mailbox, UtcOffset::UTC)
}

/// Transitions a stored Idle/Running agent to `WaitingLimit` and persists it.
///
/// # Errors
/// Returns [`AppError::NotFound`] when the agent is missing, domain errors from
/// invalid transitions, or storage failures.
pub async fn force_waiting_limit(
    agents: &dyn AgentRepo,
    id: AgentId,
    resets_at: Option<OffsetDateTime>,
) -> AppResult<Agent> {
    let Some(mut agent) = agents.get(id).await? else {
        return Err(AppError::NotFound {
            entity: "agent",
            id: id.to_string(),
        });
    };
    if matches!(agent.status(), AgentStatus::Idle) {
        agent.apply(AgentCommand::TurnStarted)?;
    }
    let provider = agent.model().provider.clone();
    agent.apply(AgentCommand::LimitHit {
        provider,
        resets_at,
    })?;
    agents.save(&agent).await?;
    Ok(agent)
}
