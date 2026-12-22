//! Coordinator Preview MCP tool.

use crate::format::{map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{parse_agent_id, project_scope, require_coord_caller};
use crate::tools::args::AgentRefArgs;
use kas_app::{PreviewServer, ServerState};
use kas_domain::{BindScope, ServerKind};

const UNAVAILABLE: &str = "server detection is not available";

#[tool_router(router = coord_preview_router, vis = "pub(crate)")]
impl McpHandler {
    /// Lists the servers an agent's processes are listening on.
    #[tool(
        description = "List the TCP servers an agent's processes are listening on (port, label, state). Stopped servers stay listed for ten minutes"
    )]
    async fn list_preview_servers(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AgentRefArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let id = parse_agent_id(&args.agent)?;
        let Some(preview) = self.app.preview() else {
            return Ok(text_err(UNAVAILABLE));
        };
        let listed = preview.list(project_scope(&caller), id).await;
        Ok(map_app_result(listed, |servers| {
            text_ok(format_servers(&servers))
        }))
    }
}

fn format_servers(servers: &[PreviewServer]) -> String {
    if servers.is_empty() {
        return "no servers detected".into();
    }
    servers
        .iter()
        .map(format_server)
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_server(server: &PreviewServer) -> String {
    let state = match server.state {
        ServerState::Up => "up",
        ServerState::Stopped => "stopped",
    };
    let link = if server.kind == ServerKind::Database {
        String::new()
    } else {
        format!(" http://localhost:{}", server.port)
    };
    let exposed = if server.bind == BindScope::Any {
        ", exposed to the network"
    } else {
        ""
    };
    let shared = if server.shared { ", shared" } else { "" };
    format!(
        ":{} {} [{state}{exposed}{shared}] pid {} `{}`{link}",
        server.port, server.label, server.pid, server.command
    )
}
