//! Maps ACP permission requests into port permission prompts.

use agent_client_protocol::v1::schema::{
    PermissionOptionKind as AcpOptionKind, RequestPermissionRequest,
};
use kas_app::PermissionPrompt;
use kas_domain::{PermissionOption, PermissionOptionKind};

/// Builds a port permission prompt from an ACP permission request.
#[must_use]
pub(crate) fn map_permission_prompt(request: &RequestPermissionRequest) -> PermissionPrompt {
    let tool_title = request
        .tool_call
        .fields
        .title
        .clone()
        .unwrap_or_else(|| "tool".to_owned());
    let description = request
        .tool_call
        .fields
        .raw_input
        .as_ref()
        .and_then(|value| {
            value
                .get("description")
                .and_then(|item| item.as_str())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| tool_title.clone());
    let options = request
        .options
        .iter()
        .map(|option| PermissionOption {
            id: option.option_id.0.to_string(),
            label: option.name.clone(),
            kind: map_option_kind(option.kind),
        })
        .collect();
    let mcp_server = request
        .tool_call
        .fields
        .name
        .as_deref()
        .and_then(mcp_server_from_tool_name);
    PermissionPrompt {
        tool_title,
        description,
        options,
        mcp_server,
        paths: request
            .tool_call
            .fields
            .locations
            .iter()
            .flatten()
            .map(|location| location.path.clone())
            .collect(),
    }
}

/// Extracts the MCP server id from a structured tool name such as `mcp__kas__list_agents`.
///
/// Returns `None` when the name is not an MCP tool identity (never uses the display title).
#[must_use]
pub(crate) fn mcp_server_from_tool_name(name: &str) -> Option<String> {
    let rest = name.strip_prefix("mcp__")?;
    let (server, tool) = rest.split_once("__")?;
    if server.is_empty() || tool.is_empty() {
        return None;
    }
    Some(server.to_owned())
}

fn map_option_kind(kind: AcpOptionKind) -> PermissionOptionKind {
    match kind {
        AcpOptionKind::AllowOnce => PermissionOptionKind::AllowOnce,
        AcpOptionKind::AllowAlways => PermissionOptionKind::AllowAlways,
        AcpOptionKind::RejectAlways => PermissionOptionKind::RejectAlways,
        // `RejectOnce` and future non_exhaustive variants.
        _ => PermissionOptionKind::RejectOnce,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_client_protocol::v1::schema::{
        PermissionOption as AcpOption, PermissionOptionId, SessionId, ToolCallLocation,
        ToolCallUpdate, ToolCallUpdateFields,
    };

    #[test]
    fn mcp_server_from_structured_tool_name() {
        assert_eq!(
            mcp_server_from_tool_name("mcp__kas__list_agents").as_deref(),
            Some("kas")
        );
        assert_eq!(
            mcp_server_from_tool_name("mcp__github__list_issues").as_deref(),
            Some("github")
        );
        assert_eq!(mcp_server_from_tool_name("Write"), None);
        assert_eq!(mcp_server_from_tool_name("mcp__kas"), None);
        assert_eq!(mcp_server_from_tool_name("kas: list_agents"), None);
    }

    #[test]
    fn permission_locations_become_paths() {
        let fields = ToolCallUpdateFields::new()
            .title(Some("Edit".to_owned()))
            .locations(Some(vec![
                ToolCallLocation::new("/wt/shared.ro/src/lib.rs"),
                ToolCallLocation::new("/wt/app/src/main.rs"),
            ]));
        let option = AcpOption::new(
            PermissionOptionId::new("reject"),
            "Reject",
            AcpOptionKind::RejectOnce,
        );
        let request = RequestPermissionRequest::new(
            SessionId::new("s1"),
            ToolCallUpdate::new("call-1", fields),
            vec![option],
        );
        let prompt = map_permission_prompt(&request);
        assert_eq!(
            prompt.paths,
            vec![
                std::path::PathBuf::from("/wt/shared.ro/src/lib.rs"),
                std::path::PathBuf::from("/wt/app/src/main.rs"),
            ]
        );
        let bare = RequestPermissionRequest::new(
            SessionId::new("s1"),
            ToolCallUpdate::new("call-2", ToolCallUpdateFields::new()),
            Vec::new(),
        );
        assert_eq!(
            map_permission_prompt(&bare).paths,
            Vec::<std::path::PathBuf>::new()
        );
    }
}
