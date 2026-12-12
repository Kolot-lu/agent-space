//! Shared JSONL helpers for ACP / headless fixture parsing.

use serde_json::Value;

/// Parses non-empty trimmed lines as JSON values; skips invalid lines.
pub(crate) fn jsonl_values(text: &str) -> impl Iterator<Item = Value> + '_ {
    text.lines().filter_map(|line| {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        serde_json::from_str(line).ok()
    })
}

/// Recorded ACP transcript rows (`dir`/`msg`): yields `msg` for inbound (`dir == "in"`) lines.
pub(crate) fn inbound_jsonl_msgs(text: &str) -> impl Iterator<Item = Value> + '_ {
    jsonl_values(text).filter_map(|row| {
        if row.get("dir").and_then(Value::as_str) != Some("in") {
            return None;
        }
        row.get("msg").cloned()
    })
}

/// Unwraps recorded `{ "msg": … }` wrapper when present; otherwise returns `value`.
#[must_use]
pub(crate) fn unwrap_msg(value: &Value) -> &Value {
    value
        .get("msg")
        .filter(|inner| inner.is_object())
        .unwrap_or(value)
}
