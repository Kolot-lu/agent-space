//! Maps failed forge responses to [`AppError`] without echoing the token.

use kas_app::AppError;
use reqwest::header::HeaderMap;
use std::time::{SystemTime, UNIX_EPOCH};

const DEFAULT_RETRY_SECS: u64 = 60;

pub(crate) fn header_text(headers: &HeaderMap, name: &str) -> Option<String> {
    headers.get(name)?.to_str().ok().map(str::to_owned)
}

fn retry_after(headers: &HeaderMap) -> u64 {
    if let Some(secs) = header_text(headers, "retry-after").and_then(|text| text.parse().ok()) {
        return secs;
    }
    let reset: Option<u64> =
        header_text(headers, "x-ratelimit-reset").and_then(|text| text.parse().ok());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    reset.map_or(DEFAULT_RETRY_SECS, |at| at.saturating_sub(now).max(1))
}

fn is_rate_limited(status: u16, headers: &HeaderMap, message: &str) -> bool {
    status == 429
        || (status == 403
            && (header_text(headers, "x-ratelimit-remaining").as_deref() == Some("0")
                || headers.contains_key("retry-after")
                || message.to_ascii_lowercase().contains("rate limit")))
}

/// Maps a failed response to the contract's error kinds. Never echoes the token.
pub(crate) fn map_error(status: u16, headers: &HeaderMap, body: &str, token: &str) -> AppError {
    let message = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|json| {
            json.get("message")
                .or_else(|| json.get("error"))
                .and_then(|value| value.as_str().map(str::to_owned))
        })
        .unwrap_or_default();
    if is_rate_limited(status, headers, &message) {
        return AppError::Busy(format!(
            "forge rate limit reached; retry after {}s",
            retry_after(headers)
        ));
    }
    let text = match status {
        300..=399 => "the forge redirected the request; redirects are refused".to_owned(),
        401 => "token is invalid or expired".to_owned(),
        403 => "token lacks permission for this repository (needs repo scope)".to_owned(),
        404 => "not found, or the token lacks repo scope".to_owned(),
        500..=599 => return AppError::Provider(format!("forge error (status {status})")),
        _ if message.is_empty() => format!("forge rejected the request (status {status})"),
        _ => format!("forge rejected the request: {message}"),
    };
    AppError::Validation(scrub(&text, token))
}

/// Replaces every copy of `token` in `text`.
pub(crate) fn scrub(text: &str, token: &str) -> String {
    if token.is_empty() {
        text.to_owned()
    } else {
        text.replace(token, "***")
    }
}
