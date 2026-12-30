//! Coordinator Preview MCP tool.

use crate::format::{map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::{parse_agent_id, project_scope, require_coord_caller};
use crate::tools::args::{AgentRefArgs, CapturePreviewArgs};
use kas_app::{PreviewServer, PreviewService, ProjectScope, ScreenshotRequest, ServerState};
use kas_domain::{AgentId, BindScope, ServerKind};

const UNAVAILABLE: &str = "server detection is not available";
/// Lines of `list_preview_servers` before the rest is only counted.
const MAX_LINES: usize = 20;

#[tool_router(router = coord_preview_router, vis = "pub(crate)")]
impl McpHandler {
    /// Lists the servers an agent's processes are listening on.
    #[tool(
        description = "List the TCP servers an agent's processes are listening on (port, label, state), running ones first. Test runs are left out, and only the last few stopped servers stay listed for ten minutes"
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
    let mut lines: Vec<String> = servers.iter().take(MAX_LINES).map(format_server).collect();
    if servers.len() > MAX_LINES {
        lines.push(format!("{} more", servers.len() - MAX_LINES));
    }
    lines.join("\n")
}

/// The command with each absolute path cut to its last part, so no home directory shows.
fn short_command(command: &str) -> String {
    command
        .split(' ')
        .map(|word| {
            let absolute = word.starts_with('/') || word.as_bytes().get(1) == Some(&b':');
            if absolute {
                word.rsplit(['/', '\\'])
                    .find(|part| !part.is_empty())
                    .unwrap_or(word)
            } else {
                word
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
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
        server.port,
        server.label,
        server.pid,
        short_command(&server.command)
    )
}
