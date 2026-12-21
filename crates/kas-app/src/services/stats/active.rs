//! Active time from assignee turns, clipped to the task window.

use kas_domain::{AgentEvent, AgentEventKind};
use std::time::Duration;
use time::OffsetDateTime;

/// Sum of turn durations clipped to `[started, finished]`.
///
/// A turn starts at the first `Started` or at each `UserMessage` and ends at the next
/// `TurnFinished`. When the log has no closed turn, falls back to `finished − started`
/// and marks the result estimated.
#[must_use]
pub(crate) fn active_time(
    events: &[AgentEvent],
    started: OffsetDateTime,
    finished: OffsetDateTime,
) -> (Duration, bool) {
    let mut open: Option<OffsetDateTime> = None;
    let mut total = Duration::ZERO;
    let mut closed = false;
    for event in events {
        match &event.kind {
            AgentEventKind::Started | AgentEventKind::UserMessage { .. } if open.is_none() => {
                open = Some(event.at);
            }
            AgentEventKind::TurnFinished { .. } => {
                if let Some(from) = open.take() {
                    closed = true;
                    total = total.saturating_add(clip(from, event.at, started, finished));
                }
            }
            _ => {}
        }
    }
    if closed {
        (total, false)
    } else {
        (wall(started, finished), true)
    }
}

fn clip(
    from: OffsetDateTime,
    until: OffsetDateTime,
    started: OffsetDateTime,
    finished: OffsetDateTime,
) -> Duration {
    let begin = from.max(started);
    let end = until.min(finished);
    wall(begin, end)
}

fn wall(started: OffsetDateTime, finished: OffsetDateTime) -> Duration {
    if finished <= started {
        return Duration::ZERO;
    }
    (finished - started).try_into().unwrap_or(Duration::ZERO)
}
