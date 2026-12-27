//! Shared scan of billed `Usage` events in the agent event log.

use crate::{AppResult, Deps};
use kas_domain::{Agent, AgentEvent, AgentEventKind, AgentId, ProjectId, TokenUsage};
use time::OffsetDateTime;

const TAIL_LIMIT: usize = 100_000;

/// One billed usage event with the agent that produced it.
pub(crate) struct UsageHit {
    /// Agent that billed the tokens.
    pub agent: Agent,
    /// Event timestamp.
    pub at: OffsetDateTime,
    /// Tokens on the event.
    pub tokens: TokenUsage,
}

/// Usage events of `project` at or after `since`.
pub(crate) async fn usage_events(
    deps: &Deps,
    project: ProjectId,
    since: OffsetDateTime,
) -> AppResult<Vec<UsageHit>> {
    let agents = deps.agents.list_all_by_project(project).await?;
    let mut hits = Vec::new();
    for agent in agents {
        let events = deps.event_log.tail(agent.id(), 0, TAIL_LIMIT).await?;
        collect_hits(&agent, events, since, &mut hits);
    }
    Ok(hits)
}

fn collect_hits(
    agent: &Agent,
    events: Vec<AgentEvent>,
    since: OffsetDateTime,
    hits: &mut Vec<UsageHit>,
) {
    for event in events {
        if event.at < since {
            continue;
        }
        if let AgentEventKind::Usage { usage } = event.kind {
            hits.push(UsageHit {
                agent: agent.clone(),
                at: event.at,
                tokens: usage,
            });
        }
    }
}

/// Every stored event of `agent`, using the same tail cap as usage backfill.
pub(crate) async fn agent_events(deps: &Deps, agent: AgentId) -> AppResult<Vec<AgentEvent>> {
    deps.event_log.tail(agent, 0, TAIL_LIMIT).await
}

/// Token total of usage events at or after `since`. Used by autonomy and backfill checks.
///
/// # Errors
/// Storage failures while listing agents or reading the event log.
pub async fn event_tokens(
    deps: &Deps,
    project: ProjectId,
    since: OffsetDateTime,
) -> AppResult<u64> {
    let hits = usage_events(deps, project, since).await?;
    Ok(hits
        .iter()
        .map(|hit| hit.tokens.total())
        .fold(0_u64, u64::saturating_add))
}
