//! Cursor agent limit-message dialect.

use super::ErrorPayload;
use super::reset_time::parse_resets_clause;
use kas_domain::LimitKind;
use time::OffsetDateTime;

/// Cursor-specific usage / rate limit phrasing.
pub(super) fn classify(
    raw: &ErrorPayload<'_>,
    now: OffsetDateTime,
) -> Option<(LimitKind, Option<OffsetDateTime>)> {
    let lower = raw.message.to_ascii_lowercase();
    if lower.contains("rate limit") {
        let resets_at = parse_resets_clause(raw.message, now);
        return Some((LimitKind::RateLimit, resets_at));
    }
    if lower.contains("usage limit") {
        let resets_at = parse_resets_clause(raw.message, now);
        return Some((LimitKind::Unknown, resets_at));
    }
    None
}
