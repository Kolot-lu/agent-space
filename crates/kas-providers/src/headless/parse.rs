//! NDJSON parsers for headless `-p --output-format stream-json` traffic.
//!
//! Accepts both raw CLI lines and recorded ACP transcript rows wrapped as
//! `{ "dir": "in"|"out", "msg": … }`. Unknown event types are skipped.

use crate::jsonl::{jsonl_values, unwrap_msg};
use crate::limits::{ErrorPayload, LimitDialect, event_for_error};
use kas_domain::{AgentEventKind, StopReason, TokenUsage};
use serde_json::Value;
use std::fs;
use std::path::Path;
use time::OffsetDateTime;

/// Maps one NDJSON object into zero or more domain events.
#[must_use]
pub(crate) fn map_headless_value(
    value: &Value,
    dialect: LimitDialect,
    now: OffsetDateTime,
) -> Vec<AgentEventKind> {
    let msg = unwrap_msg(value);
    let Some(event_type) = msg.get("type").and_then(Value::as_str) else {
        return Vec::new();
    };
    match event_type {
        "thinking" => map_thinking(msg),
        "assistant" => map_assistant(msg),
        "result" => map_result(msg, dialect, now),
        "system" => map_system(msg),
        _ => Vec::new(),
    }
}

/// Parses a full NDJSON document (fixture or captured stdout) into domain events.
///
/// Uses [`LimitDialect::Generic`] and the current UTC time for limit classification.
#[must_use]
pub fn parse_headless_ndjson(text: &str) -> Vec<AgentEventKind> {
    parse_headless_ndjson_at(text, LimitDialect::Generic, OffsetDateTime::now_utc())
}

/// Parses NDJSON with an explicit limit dialect and clock (tests / live sessions).
#[must_use]
pub fn parse_headless_ndjson_at(
    text: &str,
    dialect: LimitDialect,
    now: OffsetDateTime,
) -> Vec<AgentEventKind> {
    let mut out = Vec::new();
    for value in jsonl_values(text) {
        if value.get("dir").and_then(Value::as_str) == Some("out") {
            continue;
        }
        out.extend(map_headless_value(&value, dialect, now));
    }
    out
}

/// Reads a fixture file and maps it through [`parse_headless_ndjson`].
#[must_use]
pub fn parse_headless_fixture(path: &Path) -> Vec<AgentEventKind> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_headless_ndjson(&text)
}

/// Extracts `session_id` from the first init / result line when present.
#[must_use]
pub fn extract_session_id(text: &str) -> Option<String> {
    for value in jsonl_values(text) {
        let msg = unwrap_msg(&value);
        if let Some(id) = msg.get("session_id").and_then(Value::as_str)
            && !id.is_empty()
        {
            return Some(id.to_owned());
        }
    }
    None
}

fn map_thinking(msg: &Value) -> Vec<AgentEventKind> {
    let subtype = msg.get("subtype").and_then(Value::as_str).unwrap_or("");
    if subtype == "completed" {
        return Vec::new();
    }
    msg.get("text")
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(|text| AgentEventKind::Thought {
            text: text.to_owned(),
        })
        .into_iter()
        .collect()
}

fn map_assistant(msg: &Value) -> Vec<AgentEventKind> {
    let Some(content) = msg
        .get("message")
        .and_then(|message| message.get("content"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    content
        .iter()
        .filter_map(|block| {
            if block.get("type").and_then(Value::as_str) != Some("text") {
                return None;
            }
            let text = block.get("text").and_then(Value::as_str)?;
            if text.is_empty() {
                return None;
            }
            Some(AgentEventKind::AssistantText {
                text: text.to_owned(),
            })
        })
        .collect()
}

fn map_result(msg: &Value, dialect: LimitDialect, now: OffsetDateTime) -> Vec<AgentEventKind> {
    let mut events = Vec::new();
    if let Some(usage) = map_usage(msg.get("usage")) {
        events.push(AgentEventKind::Usage { usage });
    }
    let is_error = msg
        .get("is_error")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if is_error {
        let message = msg
            .get("result")
            .and_then(Value::as_str)
            .unwrap_or("headless turn failed");
        let payload = ErrorPayload {
            message,
            code: None,
            http_status: None,
            retry_after: None,
        };
        events.push(event_for_error(dialect, &payload, now));
        events.push(AgentEventKind::TurnFinished {
            stop_reason: StopReason::Refusal,
        });
        return events;
    }
    let stop_reason = match msg.get("stop_reason").and_then(Value::as_str) {
        Some("cancelled" | "canceled") => StopReason::Cancelled,
        Some("max_tokens") => StopReason::MaxTokens,
        _ => StopReason::EndTurn,
    };
    events.push(AgentEventKind::TurnFinished { stop_reason });
    events
}

fn map_system(msg: &Value) -> Vec<AgentEventKind> {
    if msg.get("subtype").and_then(Value::as_str) == Some("init") {
        vec![AgentEventKind::Started]
    } else {
        Vec::new()
    }
}

fn map_usage(value: Option<&Value>) -> Option<TokenUsage> {
    let usage = value?;
    let input = usage_u64(usage, &["inputTokens", "input_tokens"]).unwrap_or(0);
    let output = usage_u64(usage, &["outputTokens", "output_tokens"]).unwrap_or(0);
    let cache_read = usage_u64(usage, &["cacheReadTokens", "cache_read_input_tokens"]).unwrap_or(0);
    let cache_write =
        usage_u64(usage, &["cacheWriteTokens", "cache_creation_input_tokens"]).unwrap_or(0);
    if input == 0 && output == 0 && cache_read == 0 && cache_write == 0 {
        return None;
    }
    Some(TokenUsage {
        input,
        output,
        cache_read,
        cache_write,
    })
}

fn usage_u64(value: &Value, keys: &[&str]) -> Option<u64> {
    for key in keys {
        if let Some(n) = value.get(*key).and_then(Value::as_u64) {
            return Some(n);
        }
        if let Some(n) = value.get(*key).and_then(Value::as_i64) {
            return Some(u64::try_from(n).unwrap_or(0));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Serialize;

    #[derive(Debug, Serialize)]
    #[serde(tag = "type", rename_all = "snake_case")]
    enum EventSummary {
        Started,
        Thought,
        AssistantText { text: String },
        Usage,
        TurnFinished { stop_reason: String },
        Error { message: String },
        Other,
    }

    fn summarize(events: &[AgentEventKind]) -> Vec<EventSummary> {
        events
            .iter()
            .map(|event| match event {
                AgentEventKind::Started => EventSummary::Started,
                AgentEventKind::Thought { .. } => EventSummary::Thought,
                AgentEventKind::AssistantText { text } => {
                    EventSummary::AssistantText { text: text.clone() }
                }
                AgentEventKind::Usage { .. } => EventSummary::Usage,
                AgentEventKind::TurnFinished { stop_reason } => EventSummary::TurnFinished {
                    stop_reason: match stop_reason {
                        StopReason::EndTurn => "end_turn".to_owned(),
                        StopReason::MaxTokens => "max_tokens".to_owned(),
                        StopReason::MaxTurnRequests => "max_turn_requests".to_owned(),
                        StopReason::Refusal => "refusal".to_owned(),
                        StopReason::Cancelled => "cancelled".to_owned(),
                    },
                },
                AgentEventKind::Error { message } => EventSummary::Error {
                    message: message.clone(),
                },
                AgentEventKind::LimitHit { kind, message, .. } => EventSummary::Error {
                    message: format!("limit:{}:{message}", kind.name()),
                },
                _ => EventSummary::Other,
            })
            .collect()
    }

    #[test]
    fn parses_cursor_style_stream() {
        let ndjson = r#"
{"type":"system","subtype":"init","session_id":"sid-1","cwd":"/home/user/repo"}
{"type":"thinking","subtype":"delta","text":"hello","session_id":"sid-1"}
{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Hi!"}]},"session_id":"sid-1"}
{"type":"result","subtype":"success","is_error":false,"result":"Hi!","session_id":"sid-1","usage":{"inputTokens":10,"outputTokens":2,"cacheReadTokens":0,"cacheWriteTokens":0}}
"#;
        let events = parse_headless_ndjson(ndjson);
        assert_eq!(extract_session_id(ndjson).as_deref(), Some("sid-1"));
        insta::assert_json_snapshot!("cursor_style_stream", summarize(&events));
    }

    #[test]
    fn parses_wrapped_claude_fixture_line() {
        let line = r#"{"dir":"in","msg":{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Hi from Claude"}]}}}"#;
        let events = parse_headless_ndjson(line);
        assert!(matches!(
            events.as_slice(),
            [AgentEventKind::AssistantText { text }] if text == "Hi from Claude"
        ));
    }
}
