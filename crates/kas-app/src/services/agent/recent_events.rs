//! Reading the end of an agent's timeline with streamed text folded into whole replies.

use super::AgentService;
use crate::AppResult;
use kas_domain::{AgentEvent, AgentId, merge_text_chunks};

/// Most stored events one read looks through, however long a reply streamed.
const MAX_SCAN: u64 = 20_000;

impl AgentService {
    /// The last `count` timeline events, oldest first, with each streamed reply (and each run of
    /// thoughts) folded into one event that keeps the first chunk's `seq`.
    ///
    /// Stored chunks can be one word each, so the read widens until it holds `count` whole
    /// events, or the start of the timeline, or a fixed cap of stored events (`MAX_SCAN`).
    ///
    /// # Errors
    /// Returns [`crate::AppError::NotFound`] for a missing agent, or storage failures.
    pub async fn recent_events(&self, id: AgentId, count: usize) -> AppResult<Vec<AgentEvent>> {
        self.load_agent(id).await?;
        let Some(last) = self.deps.event_log.last_seq(id).await? else {
            return Ok(Vec::new());
        };
        let count = count.max(1);
        let mut window = (count as u64).saturating_mul(4).min(MAX_SCAN);
        loop {
            let after = last.saturating_sub(window);
            let raw = self
                .deps
                .event_log
                .tail(id, after, usize::try_from(window).unwrap_or(usize::MAX))
                .await?;
            let mut merged = merge_text_chunks(raw);
            // The first event of a window may be the tail of a reply that began before it, so
            // it only counts once there is something older to drop.
            let complete = after == 0 || window >= MAX_SCAN;
            if merged.len() > count || complete {
                let from = merged.len().saturating_sub(count);
                return Ok(merged.split_off(from));
            }
            window = window.saturating_mul(4).min(MAX_SCAN);
        }
    }
}
