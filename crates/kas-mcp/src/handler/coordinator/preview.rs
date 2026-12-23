//! Coordinator Preview MCP tool.

use crate::format::{map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{parse_agent_id, project_scope, require_coord_caller};
use crate::tools::args::{AgentRefArgs, CapturePreviewArgs};
use kas_app::{PreviewServer, PreviewService, ProjectScope, ScreenshotRequest, ServerState};
use kas_domain::{AgentId, BindScope, ServerKind};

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
        let Some((scope, id, preview)) = self.preview_target(&ctx, &args.agent)? else {
            return Ok(text_err(UNAVAILABLE));
        };
        let listed = preview.list(scope, id).await;
        Ok(map_app_result(listed, |servers| {
            text_ok(format_servers(&servers))
        }))
    }

    /// Takes a screenshot of a server an agent started.
    #[tool(
        description = "Take a PNG screenshot of a web server an agent started (port from list_preview_servers, optional path such as /settings). Returns the attachment id, which send_message can forward"
    )]
    async fn capture_preview_screenshot(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CapturePreviewArgs>,
    ) -> Result<CallToolResult, McpError> {
        let Some((scope, id, preview)) = self.preview_target(&ctx, &args.agent)? else {
            return Ok(text_err(UNAVAILABLE));
        };
        let request = ScreenshotRequest {
            port: args.port,
            path: args.path,
            ..ScreenshotRequest::default()
        };
        let shot = preview.capture(scope, id, request).await;
        Ok(map_app_result(shot, |attachment| {
            text_ok(format!(
                "screenshot saved: attachment {} ({})",
                attachment.id(),
                attachment.name()
            ))
        }))
    }
}

impl McpHandler {
    /// The caller's scope, the agent and the service; `None` when Preview is not wired.
    fn preview_target(
        &self,
        ctx: &RequestContext<RoleServer>,
        agent: &str,
    ) -> Result<Option<(ProjectScope, AgentId, &PreviewService)>, McpError> {
        let caller = require_coord_caller(ctx, &self.tokens)?;
        let id = parse_agent_id(agent)?;
        Ok(self
            .app
            .preview()
            .map(|preview| (project_scope(&caller), id, preview)))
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
