//! Claude Code / Claude ACP limit-message dialect.

use super::ErrorPayload;
use super::generic::is_non_provider_limit;
use super::reset_time::{parse_resets_clause, parse_unix_pipe_reset};
use kas_domain::LimitKind;
use time::OffsetDateTime;

/// Claude-specific shapes; the caller falls back to generic on `None`.
pub(super) fn classify(
    raw: &ErrorPayload<'_>,
    now: OffsetDateTime,
) -> Option<(LimitKind, Option<OffsetDateTime>)> {
    let message = raw.message;
    let lower = message.to_ascii_lowercase();
    if is_non_provider_limit(&lower) || !looks_like_claude_limit(&lower) {
        return None;
    }
    let kind = claude_kind(&lower);
    let resets_at = parse_unix_pipe_reset(message).or_else(|| parse_resets_clause(message, now));
    Some((kind, resets_at))
}

fn looks_like_claude_limit(lower: &str) -> bool {
    lower.contains("hit your limit")
        || lower.contains("session limit")
        || lower.contains("usage limit reached")
        || lower.contains("limit reached")
        || lower.contains("5-hour limit")
        || lower.contains("5 hour limit")
        || lower.contains("weekly limit")
}

fn claude_kind(lower: &str) -> LimitKind {
    if lower.contains("5-hour") || lower.contains("5 hour") || lower.contains("session limit") {
        LimitKind::Window5h
    } else if lower.contains("weekly") {
        LimitKind::Weekly
    } else {
        LimitKind::Unknown
    }
}
