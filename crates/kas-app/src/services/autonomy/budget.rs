//! Token and wall-time budget accounting for one autonomy run.

use crate::AppResult;
use crate::Deps;
use kas_domain::{AgentEventKind, AutonomyMode, ProjectId};
use time::OffsetDateTime;

const TAIL_LIMIT: usize = 100_000;

/// Stored agent totals for `project`.
pub(super) async fn stored_tokens(deps: &Deps, project: ProjectId) -> AppResult<u64> {
    let agents = deps.agents.list_by_project(project).await?;
    Ok(agents
        .iter()
        .map(|agent| agent.token_usage().total())
        .fold(0_u64, u64::saturating_add))
}

/// Usage events at or after `since`.
pub(super) async fn event_tokens(
    deps: &Deps,
    project: ProjectId,
    since: OffsetDateTime,
) -> AppResult<u64> {
    let agents = deps.agents.list_by_project(project).await?;
    let mut total = 0_u64;
    for agent in agents {
        let events = deps.event_log.tail(agent.id(), 0, TAIL_LIMIT).await?;
        for event in events {
            if event.at < since {
                continue;
            }
            if let AgentEventKind::Usage { usage } = event.kind {
                total = total.saturating_add(usage.total());
            }
        }
    }
    Ok(total)
}

/// Whole minutes from `since` to `now`.
#[must_use]
pub(super) fn elapsed_minutes(since: OffsetDateTime, now: OffsetDateTime) -> u32 {
    let secs = (now - since).whole_seconds().max(0);
    u32::try_from(secs / 60).unwrap_or(u32::MAX)
}

/// Coordinator report footer for the current mode.
#[must_use]
pub(super) fn guidance_line(mode: AutonomyMode) -> &'static str {
    match mode {
        AutonomyMode::Manual => {
            "autonomy: manual — propose the next task to the user, don't start it"
        }
        AutonomyMode::Semi => "autonomy: semi — continue within the current phase",
        AutonomyMode::Auto => "autonomy: auto — continue until the goal",
    }
}
