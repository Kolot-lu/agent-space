//! Replay recorded ACP JSONL fixtures through [`super::map`] (offline protocol drift checks).

use super::map::{map_permission_prompt, map_session_update};
use crate::jsonl::inbound_jsonl_msgs;
use agent_client_protocol::v1::schema::{RequestPermissionRequest, SessionUpdate};
use kas_app::PermissionPrompt;
use kas_domain::AgentEventKind;
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::Path;

/// One mapped item from a recorded ACP session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum MappedTraffic {
    /// Domain event produced from `session/update`.
    Event(AgentEventKind),
    /// Permission prompt from `session/request_permission`.
    Permission {
        tool_title: String,
        description: String,
        options: Vec<MappedOption>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct MappedOption {
    id: String,
    label: String,
    kind: String,
}

/// Reads a recorded ACP JSONL transcript (`dir`/`msg` lines) and maps inbound traffic.
///
/// Lines are `{ "dir": "in"|"out", "msg": <json-rpc> }`. Only inbound
/// `session/update` and `session/request_permission` are mapped; deserialize
/// failures for a single line are skipped (protocol noise / unknown variants).
#[must_use]
pub(crate) fn replay_fixture_file(path: &Path) -> Vec<MappedTraffic> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    replay_fixture_jsonl(&text)
}

/// Maps inbound ACP traffic from a JSONL string (same shape as recorded fixtures).
#[must_use]
pub(crate) fn replay_fixture_jsonl(text: &str) -> Vec<MappedTraffic> {
    let mut out = Vec::new();
    for msg in inbound_jsonl_msgs(text) {
        let Some(method) = msg.get("method").and_then(Value::as_str) else {
            continue;
        };
        let Some(params) = msg.get("params") else {
            continue;
        };
        match method {
            "session/update" => {
                let Some(update_value) = params.get("update") else {
                    continue;
                };
                let Ok(update) = serde_json::from_value::<SessionUpdate>(update_value.clone())
                else {
                    continue;
                };
                for event in map_session_update(update) {
                    out.push(MappedTraffic::Event(event));
                }
            }
            "session/request_permission" => {
                let Ok(request) =
                    serde_json::from_value::<RequestPermissionRequest>(params.clone())
                else {
                    continue;
                };
                out.push(map_permission_item(map_permission_prompt(&request)));
            }
            _ => {}
        }
    }
    out
}

fn map_permission_item(prompt: PermissionPrompt) -> MappedTraffic {
    MappedTraffic::Permission {
        tool_title: prompt.tool_title,
        description: prompt.description,
        options: prompt
            .options
            .into_iter()
            .map(|option| MappedOption {
                id: option.id,
                label: option.label,
                kind: format!("{:?}", option.kind),
            })
            .collect(),
    }
}

/// Snapshot row for a `ToolCall` event; optional fields appear only when set.
fn tool_call_row(call: &AgentEventKind) -> Value {
    let AgentEventKind::ToolCall {
        title,
        tool_kind,
        description,
        added,
        removed,
        ..
    } = call
    else {
        return Value::Null;
    };
    let mut row = serde_json::json!({
        "kind": "event",
        "type": "tool_call",
        "title": title,
        "tool_kind": tool_kind,
    });
    for (key, value) in [
        ("description", description.clone().map(Value::from)),
        ("added", added.map(Value::from)),
        ("removed", removed.map(Value::from)),
    ] {
        if let Some(value) = value {
            row[key] = value;
        }
    }
    row
}

/// Stable summary for snapshots: drop ids/text/token counts; collapse text chunks.
#[must_use]
pub(crate) fn summarize_traffic(items: &[MappedTraffic]) -> Vec<Value> {
    let mut out = Vec::new();
    let mut pending_text = 0_usize;
    let flush_text = |count: &mut usize, out: &mut Vec<Value>| {
        if *count > 0 {
            out.push(serde_json::json!({
                "kind": "event",
                "type": "assistant_text",
                "chunks": *count,
            }));
            *count = 0;
        }
    };
    for item in items {
        match item {
            MappedTraffic::Event(AgentEventKind::AssistantText { .. }) => {
                pending_text += 1;
            }
            MappedTraffic::Event(AgentEventKind::Thought { .. }) => {
                flush_text(&mut pending_text, &mut out);
                out.push(serde_json::json!({
                    "kind": "event",
                    "type": "thought"
                }));
            }
            MappedTraffic::Event(call @ AgentEventKind::ToolCall { .. }) => {
                flush_text(&mut pending_text, &mut out);
                out.push(tool_call_row(call));
            }
            MappedTraffic::Event(AgentEventKind::ToolResult { status, .. }) => {
                flush_text(&mut pending_text, &mut out);
                out.push(serde_json::json!({
                    "kind": "event",
                    "type": "tool_result",
                    "status": status,
                }));
            }
            MappedTraffic::Event(AgentEventKind::Usage { .. }) => {
                flush_text(&mut pending_text, &mut out);
                out.push(serde_json::json!({
                    "kind": "event",
                    "type": "usage",
                }));
            }
            MappedTraffic::Event(AgentEventKind::ContextUsage { .. }) => {
                flush_text(&mut pending_text, &mut out);
                out.push(serde_json::json!({
                    "kind": "event",
                    "type": "context_usage",
                }));
            }
            MappedTraffic::Event(AgentEventKind::Plan { entries }) => {
                flush_text(&mut pending_text, &mut out);
                out.push(serde_json::json!({
                    "kind": "event",
                    "type": "plan",
                    "entries": entries.len(),
                }));
            }
            MappedTraffic::Event(other) => {
                flush_text(&mut pending_text, &mut out);
                out.push(serde_json::json!({
                    "kind": "event",
                    "type": format!("{other:?}").split_whitespace().next().unwrap_or("other"),
                }));
            }
            MappedTraffic::Permission {
                tool_title,
                options,
                ..
            } => {
                flush_text(&mut pending_text, &mut out);
                out.push(serde_json::json!({
                    "kind": "permission",
                    "tool_title": tool_title,
                    "options": options.iter().map(|option| {
                        serde_json::json!({ "id": option.id, "kind": option.kind })
                    }).collect::<Vec<_>>(),
                }));
            }
        }
    }
    flush_text(&mut pending_text, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/claude")
            .join(name)
    }

    #[test]
    fn snapshot_basic_stream() {
        let mapped = replay_fixture_file(&fixture("basic.jsonl"));
        assert!(
            mapped.iter().any(|item| {
                matches!(
                    item,
                    MappedTraffic::Event(AgentEventKind::AssistantText { .. })
                )
            }),
            "expected assistant text in basic fixture"
        );
        let summary = summarize_traffic(&mapped);
        insta::assert_json_snapshot!("claude_basic_stream", summary);
    }

    #[test]
    fn snapshot_tool_permission() {
        let mapped = replay_fixture_file(&fixture("tool-permission.jsonl"));
        assert!(
            mapped
                .iter()
                .any(|item| matches!(item, MappedTraffic::Permission { .. })),
            "expected permission prompts in tool-permission fixture"
        );
        let summary = summarize_traffic(&mapped);
        insta::assert_json_snapshot!("claude_tool_permission", summary);
    }

    #[test]
    fn snapshot_cancel_has_updates() {
        let mapped = replay_fixture_file(&fixture("cancel.jsonl"));
        // Cancel recordings may have few mappable updates before cancel; still snapshot.
        let summary = summarize_traffic(&mapped);
        insta::assert_json_snapshot!("claude_cancel", summary);
    }
}
