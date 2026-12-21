//! Maps [`LaunchSpec`] MCP servers onto ACP `session/new` entries.

use agent_client_protocol::v1::schema::{
    EnvVariable, HttpHeader, McpServer, McpServerHttp, McpServerStdio,
};
use kas_app::{LaunchMcpServer, LaunchSpec, LaunchTransport, McpEndpoint, OWN_MCP_SERVER};

/// Own server first, then extra servers. An extra server named `kas` is dropped.
pub(super) fn session_mcp_servers(spec: &LaunchSpec) -> Vec<McpServer> {
    let mut servers = Vec::new();
    if let Some(endpoint) = &spec.mcp {
        servers.push(own_server(endpoint));
    }
    for extra in &spec.extra_mcp {
        if extra.name.as_str() == OWN_MCP_SERVER {
            continue;
        }
        servers.push(map_extra(extra));
    }
    servers
}

fn own_server(endpoint: &McpEndpoint) -> McpServer {
    McpServer::Http(
        McpServerHttp::new(OWN_MCP_SERVER, endpoint.url.clone()).headers(vec![HttpHeader::new(
            "Authorization",
            format!("Bearer {}", endpoint.bearer_token),
        )]),
    )
}

fn map_extra(server: &LaunchMcpServer) -> McpServer {
    match &server.transport {
        LaunchTransport::Stdio { command, args, env } => McpServer::Stdio(
            McpServerStdio::new(server.name.as_str(), command.clone())
                .args(args.clone())
                .env(
                    env.iter()
                        .map(|(name, value)| EnvVariable::new(name.clone(), value.clone()))
                        .collect(),
                ),
        ),
        LaunchTransport::Http { url, headers } => McpServer::Http(
            McpServerHttp::new(server.name.as_str(), url.clone()).headers(
                headers
                    .iter()
                    .map(|(name, value)| HttpHeader::new(name.clone(), value.clone()))
                    .collect(),
            ),
        ),
    }
}
