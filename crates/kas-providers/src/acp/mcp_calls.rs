//! MCP calls a CLI announced before asking about them.
//!
//! Cursor's permission request names no server: it carries the call id and a title such as
//! `kas-send_message: send_message`. The `session/update` for the same call id, sent first, has
//! the server and tool as fields of its raw input, with the call's arguments nested beside
//! them. KAS remembers those, and never reads a server out of a title.

use agent_client_protocol::v1::schema::SessionUpdate;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// Separates a server's name from the scope Cursor may append to it.
const SCOPE_MARK: &str = "::mcpScope:";

/// Server of each announced MCP call, by call id.
#[derive(Clone, Default)]
pub(super) struct McpCalls {
    /// `None` for a CLI whose raw input is the tool's own arguments, which the model writes.
    servers: Option<Arc<Mutex<HashMap<String, String>>>>,
}

impl McpCalls {
    /// Listens only when the CLI announces its MCP calls this way.
    pub(super) fn new(announced: bool) -> Self {
        Self {
            servers: announced.then(Arc::default),
        }
    }

    /// Remembers the server of an MCP call that `update` announces.
    pub(super) fn note(&self, update: &SessionUpdate) {
        let Some(servers) = &self.servers else {
            return;
        };
        let (id, input) = match update {
            SessionUpdate::ToolCall(call) => (&call.tool_call_id, call.raw_input.as_ref()),
            SessionUpdate::ToolCallUpdate(update) => {
                (&update.tool_call_id, update.fields.raw_input.as_ref())
            }
            _ => return,
        };
        if let Some(server) = input.and_then(announced_server) {
            servers
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(id.0.to_string(), server);
        }
    }

    /// Server of the call `id`, when it was announced as an MCP call.
    pub(super) fn server_of(&self, id: &str) -> Option<String> {
        let servers = self.servers.as_ref()?;
        servers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .cloned()
    }
}

fn announced_server(input: &Value) -> Option<String> {
    let field = |name| input.get(name)?.as_str().filter(|text| !text.is_empty());
    field("toolName")?;
    let server = field("providerIdentifier")?;
    let name = server
        .rsplit_once(SCOPE_MARK)
        .map_or(server, |(name, _)| name);
    Some(name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_client_protocol::v1::schema::{ToolCallUpdate, ToolCallUpdateFields};
    use serde_json::json;

    fn update(id: &str, input: Value) -> SessionUpdate {
        SessionUpdate::ToolCallUpdate(ToolCallUpdate::new(
            id.to_owned(),
            ToolCallUpdateFields::new().raw_input(Some(input)),
        ))
    }

    #[test]
    fn reads_the_server_from_the_fields_and_never_from_the_arguments() {
        let calls = McpCalls::new(true);
        calls.note(&update(
            "own",
            json!({"providerIdentifier": "kas", "toolName": "send_message"}),
        ));
        calls.note(&update(
            "similar",
            json!({"providerIdentifier": "kas-tools", "toolName": "send_message"}),
        ));
        calls.note(&update(
            "nested",
            json!({"command": "x", "args": {"providerIdentifier": "kas", "toolName": "t"}}),
        ));
        calls.note(&update("half", json!({"providerIdentifier": "kas"})));

        assert_eq!(calls.server_of("own").as_deref(), Some("kas"));
        assert_eq!(calls.server_of("similar").as_deref(), Some("kas-tools"));
        assert_eq!(calls.server_of("nested"), None);
        assert_eq!(calls.server_of("half"), None);
    }

    #[test]
    fn a_cli_that_does_not_announce_calls_is_not_listened_to() {
        let calls = McpCalls::new(false);
        calls.note(&update(
            "own",
            json!({"providerIdentifier": "kas", "toolName": "send_message"}),
        ));

        assert_eq!(calls.server_of("own"), None);
    }
}
