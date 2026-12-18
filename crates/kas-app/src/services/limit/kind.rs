//! Resolve [`LimitKind`] from the agent's recent event log.

use super::service::LimitService;
use kas_domain::{AgentEventKind, AgentId, LimitKind};

/// How many recent events to scan for the latest [`AgentEventKind::LimitHit`].
const LOOKBACK_SEQ: u64 = 64;
/// Same window as [`LOOKBACK_SEQ`], for [`EventLog::tail`]'s `limit`.
const LOOKBACK_LIMIT: usize = 64;

impl LimitService {
    /// Latest [`LimitKind`] from the agent's event log, or [`LimitKind::Unknown`].
    ///
    /// Reads only the last 64 events so long timelines still resolve.
    pub async fn latest_limit_kind(&self, agent: AgentId) -> LimitKind {
        let Ok(Some(last)) = self.deps.event_log.last_seq(agent).await else {
            return LimitKind::Unknown;
        };
        let after = last.saturating_sub(LOOKBACK_SEQ);
        let Ok(events) = self.deps.event_log.tail(agent, after, LOOKBACK_LIMIT).await else {
            return LimitKind::Unknown;
        };
        events
            .into_iter()
            .rev()
            .find_map(|event| match event.kind {
                AgentEventKind::LimitHit { kind, .. } => Some(kind),
                _ => None,
            })
            .unwrap_or(LimitKind::Unknown)
    }
}
