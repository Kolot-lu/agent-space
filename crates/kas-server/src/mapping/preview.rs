//! Preview server DTOs.

use super::time::unix_millis;
use kas_app::{PreviewServer, ServerState};
use kas_domain::{BindScope, ServerKind};
use kas_protocol::{BindScopeDto, PreviewServerDto, ServerKindDto, ServerStateDto};

/// Maps a detected server to the wire DTO.
#[must_use]
pub(crate) fn preview_server(server: &PreviewServer) -> PreviewServerDto {
    PreviewServerDto {
        agent: kas_protocol::AgentId::new(server.agent.to_string()),
        port: server.port,
        bind: match server.bind {
            BindScope::Loopback => BindScopeDto::Loopback,
            BindScope::Any => BindScopeDto::Any,
        },
        kind: match server.kind {
            ServerKind::Frontend => ServerKindDto::Frontend,
            ServerKind::Backend => ServerKindDto::Backend,
            ServerKind::Static => ServerKindDto::Static,
            ServerKind::Database => ServerKindDto::Database,
            ServerKind::Other => ServerKindDto::Other,
        },
        label: server.label.clone(),
        command: server.command.clone(),
        pid: server.pid,
        state: match server.state {
            ServerState::Up => ServerStateDto::Up,
            ServerState::Stopped => ServerStateDto::Stopped,
        },
        shared: server.shared,
        since: unix_millis(server.since),
        last_seen: unix_millis(server.last_seen),
    }
}
