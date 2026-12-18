//! Classify provider error payloads into domain limit hits.

mod claude;
mod cursor;
mod generic;
mod reset_time;

use kas_domain::LimitKind;
use time::OffsetDateTime;

/// Raw fields from an ACP / headless / HTTP error that may describe a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ErrorPayload<'a> {
    /// Human-readable error text.
    pub message: &'a str,
    /// JSON-RPC or provider error code when known.
    pub code: Option<i64>,
    /// HTTP status when the error came from an HTTP response.
    pub http_status: Option<u16>,
    /// Raw `Retry-After` header value (seconds or HTTP-date) when present.
    pub retry_after: Option<&'a str>,
}

/// Which provider's limit-message dialect to try before the generic parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LimitDialect {
    /// Claude Code / Claude ACP phrasing.
    Claude,
    /// Cursor agent phrasing.
    Cursor,
    /// Provider-agnostic fallbacks only.
    #[default]
    Generic,
}

/// Classifies a provider error as a limit hit, or `None` when it is not a limit.
///
/// Runs the dialect-specific parser first, then the generic one.
#[must_use]
pub fn classify_error(
    dialect: LimitDialect,
    raw: &ErrorPayload<'_>,
    now: OffsetDateTime,
) -> Option<(LimitKind, Option<OffsetDateTime>)> {
    let dialect_hit = match dialect {
        LimitDialect::Claude => claude::classify(raw, now),
        LimitDialect::Cursor => cursor::classify(raw, now),
        LimitDialect::Generic => None,
    };
    dialect_hit.or_else(|| generic::classify(raw, now))
}

/// Builds a timeline event for a classified (or unclassified) provider error.
#[must_use]
pub fn event_for_error(
    dialect: LimitDialect,
    raw: &ErrorPayload<'_>,
    now: OffsetDateTime,
) -> kas_domain::AgentEventKind {
    match classify_error(dialect, raw, now) {
        Some((kind, resets_at)) => kas_domain::AgentEventKind::LimitHit {
            kind,
            resets_at,
            message: raw.message.to_owned(),
        },
        None => kas_domain::AgentEventKind::Error {
            message: raw.message.to_owned(),
        },
    }
}
