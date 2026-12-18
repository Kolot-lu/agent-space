//! Next-check scheduling helpers for limit timers.

use crate::ports::LimitState;
use kas_domain::{AgentId, LimitKind, ProviderId};
use std::time::Duration as StdDuration;
use time::{Duration, OffsetDateTime};

/// Seconds added after a known reset before probing.
pub const RESET_GRACE_SECS: i64 = 30;
/// Backoff minutes for unknown resets / failed probes (then stays at 60).
pub const BACKOFF_MINUTES: &[i64] = &[5, 10, 20, 40, 60];
/// Gap between follow-up resumes after a successful probe.
pub const FOLLOW_UP_GAP: StdDuration = StdDuration::from_secs(10);
/// Continue prompt delivered on resume.
pub const CONTINUE_PROMPT: &str =
    "Provider limit has reset. Continue the task from where you stopped.";

/// Minutes to wait for the given attempt counter (0 = first unknown / first failed probe).
#[must_use]
pub(super) fn backoff_minutes(attempt: u32) -> i64 {
    BACKOFF_MINUTES.get(attempt as usize).copied().unwrap_or(60)
}

pub(super) fn new_timer(
    provider: ProviderId,
    kind: LimitKind,
    resets_at: Option<OffsetDateTime>,
    now: OffsetDateTime,
    agent: AgentId,
) -> LimitState {
    LimitState {
        provider,
        kind,
        resets_at,
        next_check_at: next_check_for(resets_at, 0, now),
        attempt: 0,
        agents: vec![agent],
    }
}

pub(super) fn next_check_for(
    resets_at: Option<OffsetDateTime>,
    attempt: u32,
    now: OffsetDateTime,
) -> OffsetDateTime {
    match resets_at {
        Some(at) => at + Duration::seconds(RESET_GRACE_SECS),
        None => now + Duration::minutes(backoff_minutes(attempt)),
    }
}

pub(super) fn later_reset(
    a: Option<OffsetDateTime>,
    b: Option<OffsetDateTime>,
) -> Option<OffsetDateTime> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.max(y)),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}

pub(super) fn merge_kind(current: LimitKind, incoming: LimitKind) -> LimitKind {
    if current == LimitKind::Unknown {
        incoming
    } else {
        current
    }
}
