//! Compaction signals for the scripted fake agent.

use agent_client_protocol::v1::schema::{
    CompactionStatus, CompactionUpdate, Meta, ReadTextFileRequest, SessionId, SessionNotification,
    SessionUpdate, ToolCall, ToolCallStatus, ToolCallUpdate, ToolCallUpdateFields, ToolKind,
};
use agent_client_protocol::{Client, Result};
use serde_json::json;

/// Sends one ACP `compaction_update` (default status `completed`).
pub(crate) fn notify_update(
    cx: &agent_client_protocol::v1::ConnectionTo<Client>,
    session_id: &SessionId,
    status: Option<&str>,
) -> Result<()> {
    let status = match status {
        Some("in_progress") => CompactionStatus::InProgress,
        Some("failed") => CompactionStatus::Failed,
        Some("cancelled") => CompactionStatus::Cancelled,
        _ => CompactionStatus::Completed,
    };
    cx.send_notification(SessionNotification::new(
        session_id.clone(),
        SessionUpdate::CompactionUpdate(CompactionUpdate::new("fake-compaction-1", status)),
    ))
}

/// Sends the legacy Claude shape: an in-progress `compact` tool call, then its completion.
pub(crate) fn notify_legacy(
    cx: &agent_client_protocol::v1::ConnectionTo<Client>,
    session_id: &SessionId,
) -> Result<()> {
    let meta = legacy_meta();
    let call = ToolCall::new("fake-compact-1", "Compact conversation")
        .kind(ToolKind::Think)
        .status(ToolCallStatus::InProgress)
        .meta(meta.clone());
    cx.send_notification(SessionNotification::new(
        session_id.clone(),
        SessionUpdate::ToolCall(call),
    ))?;
    let done = ToolCallUpdate::new(
        "fake-compact-1",
        ToolCallUpdateFields::new().status(Some(ToolCallStatus::Completed)),
    )
    .meta(meta);
    cx.send_notification(SessionNotification::new(
        session_id.clone(),
        SessionUpdate::ToolCallUpdate(done),
    ))
}

fn legacy_meta() -> Meta {
    match json!({ "claudeCode": { "toolName": "compact" } }) {
        serde_json::Value::Object(map) => map,
        _ => Meta::new(),
    }
}

/// Returns once the client has handled every compaction signal sent so far. The client answers
/// requests after the notifications that preceded them, so a read request it always refuses is
/// a barrier: the turn can end afterwards without racing the client's handling of the signal.
pub(crate) async fn settle(
    cx: &agent_client_protocol::v1::ConnectionTo<Client>,
    session_id: &SessionId,
) {
    let barrier = ReadTextFileRequest::new(session_id.clone(), "/.kas-fake-compaction-barrier");
    let _ = cx.send_request(barrier).block_task().await;
}
