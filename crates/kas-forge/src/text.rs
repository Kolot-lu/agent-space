//! Small text helpers shared by both clients.

use kas_app::{AppError, AppResult};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// Last `max_bytes` of `text`, cut on a character boundary.
pub(crate) fn tail(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let mut start = text.len() - max_bytes;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    text[start..].to_owned()
}

/// Whether `id` is a non-empty run of ASCII digits (safe to put in a path).
pub(crate) fn is_numeric_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit())
}

/// Parses an RFC 3339 timestamp from a forge payload.
pub(crate) fn parse_time(value: &str) -> AppResult<OffsetDateTime> {
    OffsetDateTime::parse(value, &Rfc3339)
        .map_err(|_| AppError::Provider("forge returned an invalid timestamp".into()))
}

/// Formats a timestamp for a query parameter.
pub(crate) fn format_time(value: OffsetDateTime) -> AppResult<String> {
    value
        .format(&Rfc3339)
        .map_err(|_| AppError::Validation("invalid timestamp".into()))
}

/// Parses a JSON body into `T`.
pub(crate) fn parse_json<T: serde::de::DeserializeOwned>(body: &str) -> AppResult<T> {
    serde_json::from_str(body)
        .map_err(|_| AppError::Provider("forge returned an unexpected response".into()))
}

/// Percent-encodes one path segment (branch names, GitLab project paths).
pub(crate) fn encode_segment(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::tail;

    #[test]
    fn tail_keeps_the_end_on_a_char_boundary() {
        assert_eq!(tail("abcdef", 3), "def");
        assert_eq!(tail("abc", 10), "abc");
        assert_eq!(tail("a\u{e9}b", 2), "b");
        assert_eq!(tail("abc", 0), "");
    }
}
