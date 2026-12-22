//! Context-compaction signals: ACP `compaction_update` and the legacy Claude `compact` tool call.

use agent_client_protocol::v1::schema::{CompactionStatus, CompactionUpdate, Meta, ToolCallStatus};
use kas_domain::AgentEventKind;

/// Tool name Claude reports for its synthetic compaction tool call.
const LEGACY_TOOL_NAME: &str = "compact";

/// `Compacted` for a finished compaction. `in_progress`, `failed` and `cancelled` map to nothing.
pub(super) fn from_update(update: &CompactionUpdate) -> Option<AgentEventKind> {
    matches!(update.status, CompactionStatus::Completed).then_some(AgentEventKind::Compacted)
}

/// `Compacted` for a completed legacy `compact` tool call or call update.
///
/// The adapter sends this shape until the client advertises `session.compaction`.
pub(super) fn from_legacy_tool(
    meta: Option<&Meta>,
    status: Option<ToolCallStatus>,
) -> Option<AgentEventKind> {
    let name = meta?.get("claudeCode")?.get("toolName")?.as_str()?;
    (name == LEGACY_TOOL_NAME && status == Some(ToolCallStatus::Completed))
        .then_some(AgentEventKind::Compacted)
}

#[cfg(test)]
mod tests {
    use super::super::map::map_session_update;
    use agent_client_protocol::v1::schema::{
        CompactionStatus, CompactionUpdate, SessionUpdate, ToolCall, ToolCallStatus,
        ToolCallUpdate, ToolCallUpdateFields,
    };
    use kas_domain::AgentEventKind;
    use serde_json::json;

    fn update(status: CompactionStatus) -> Vec<AgentEventKind> {
        map_session_update(SessionUpdate::CompactionUpdate(CompactionUpdate::new(
            "c1", status,
        )))
    }

    fn legacy_meta(name: &str) -> agent_client_protocol::v1::schema::Meta {
        match json!({ "claudeCode": { "toolName": name } }) {
            serde_json::Value::Object(map) => map,
            _ => unreachable!("json object literal"),
        }
    }

    #[test]
    fn completed_update_is_compacted() {
        assert_eq!(
            update(CompactionStatus::Completed),
            vec![AgentEventKind::Compacted]
        );
    }

    #[test]
    fn unfinished_updates_are_ignored() {
        for status in [
            CompactionStatus::InProgress,
            CompactionStatus::Failed,
            CompactionStatus::Cancelled,
            CompactionStatus::Other("_vendor".into()),
        ] {
            assert_eq!(update(status), Vec::<AgentEventKind>::new());
        }
    }

    #[test]
    fn completed_legacy_tool_call_is_compacted() {
        let call = ToolCall::new("t1", "Compact conversation")
            .status(ToolCallStatus::Completed)
            .meta(legacy_meta("compact"));
        let events = map_session_update(SessionUpdate::ToolCall(call));
        assert_eq!(events.last(), Some(&AgentEventKind::Compacted));
    }

    #[test]
    fn legacy_tool_call_update_needs_completion_and_name() {
        let fields = |status| ToolCallUpdateFields::new().status(Some(status));
        let done = ToolCallUpdate::new("t1", fields(ToolCallStatus::Completed))
            .meta(legacy_meta("compact"));
        let events = map_session_update(SessionUpdate::ToolCallUpdate(done));
        assert!(events.contains(&AgentEventKind::Compacted));
        for (status, name) in [
            (ToolCallStatus::InProgress, "compact"),
            (ToolCallStatus::Failed, "compact"),
            (ToolCallStatus::Completed, "bash"),
        ] {
            let other = ToolCallUpdate::new("t1", fields(status)).meta(legacy_meta(name));
            let events = map_session_update(SessionUpdate::ToolCallUpdate(other));
            assert!(!events.contains(&AgentEventKind::Compacted), "{name}");
        }
    }

    #[test]
    fn plain_completed_tool_call_is_not_compaction() {
        let call = ToolCall::new("t1", "ls").status(ToolCallStatus::Completed);
        let events = map_session_update(SessionUpdate::ToolCall(call));
        assert!(!events.contains(&AgentEventKind::Compacted));
    }
}
