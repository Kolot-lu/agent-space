//! Provider-agnostic limit detection (HTTP 429, common phrases).

use super::ErrorPayload;
use super::reset_time::{parse_resets_clause, parse_retry_after};
use kas_domain::LimitKind;
use time::OffsetDateTime;

/// Shared fallbacks after a dialect-specific miss.
pub(super) fn classify(
    raw: &ErrorPayload<'_>,
    now: OffsetDateTime,
) -> Option<(LimitKind, Option<OffsetDateTime>)> {
    if let Some(hit) = classify_http(raw, now) {
        return Some(hit);
    }
    classify_message(raw.message, now)
}

fn classify_http(
    raw: &ErrorPayload<'_>,
    now: OffsetDateTime,
) -> Option<(LimitKind, Option<OffsetDateTime>)> {
    if raw.http_status != Some(429) {
        return None;
    }
    let resets_at = raw
        .retry_after
        .and_then(|value| parse_retry_after(value, now));
    Some((LimitKind::RateLimit, resets_at))
}

fn classify_message(
    message: &str,
    now: OffsetDateTime,
) -> Option<(LimitKind, Option<OffsetDateTime>)> {
    let lower = message.to_ascii_lowercase();
    if is_non_provider_limit(&lower) {
        return None;
    }
    if message_suggests_rate_limit(&lower) {
        let resets_at = parse_resets_clause(message, now);
        return Some((LimitKind::RateLimit, resets_at));
    }
    if lower.contains("usage limit") || lower.contains("quota") {
        let resets_at = parse_resets_clause(message, now);
        return Some((LimitKind::Unknown, resets_at));
    }
    None
}

fn message_suggests_rate_limit(lower: &str) -> bool {
    lower.contains("rate limit")
        || lower.contains("too many requests")
        || lower.contains("overloaded")
}

/// Token / context ceilings are not account provider limits.
pub(super) fn is_non_provider_limit(lower: &str) -> bool {
    lower.contains("context limit")
        || lower.contains("output token limit")
        || lower.contains("max token")
        || lower.contains("token limit")
}
