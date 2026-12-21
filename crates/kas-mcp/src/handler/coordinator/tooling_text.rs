//! Compact text for MCP server listings. Secret values are never included.

use kas_app::{EnvBindingView, McpServerView, TransportView};
use kas_domain::{RoleFilter, ToolSource};

/// One line per listed server: name, transport, roles, enabled, source, binding names.
pub(super) fn format_servers(servers: &[McpServerView]) -> String {
    if servers.is_empty() {
        return "(no MCP servers)".into();
    }
    servers
        .iter()
        .map(format_one)
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_one(server: &McpServerView) -> String {
    format!(
        "{} {} roles={} enabled={} source={} {}",
        server.name.as_str(),
        transport_kind(&server.transport),
        roles_label(&server.roles),
        server.enabled,
        source_label(&server.source),
        bindings_label(&server.transport)
    )
}

fn transport_kind(transport: &TransportView) -> &'static str {
    match transport {
        TransportView::Stdio { .. } => "stdio",
        TransportView::Http { .. } => "http",
    }
}

fn roles_label(roles: &RoleFilter) -> String {
    match roles {
        RoleFilter::All => "all".into(),
        RoleFilter::Roles(names) => names
            .iter()
            .map(kas_domain::RoleName::as_str)
            .collect::<Vec<_>>()
            .join(","),
    }
}

fn source_label(source: &ToolSource) -> String {
    match source {
        ToolSource::User => "user".into(),
        ToolSource::Catalog { entry } => format!("catalog:{entry}"),
        ToolSource::Repo { path } => format!("repo:{path}"),
    }
}

fn bindings_label(transport: &TransportView) -> String {
    let bindings = match transport {
        TransportView::Stdio { env, .. } => env,
        TransportView::Http { headers, .. } => headers,
    };
    if bindings.is_empty() {
        return "bindings=-".into();
    }
    let parts: Vec<String> = bindings.iter().map(binding_part).collect();
    format!("bindings={}", parts.join(","))
}

fn binding_part(binding: &EnvBindingView) -> String {
    match &binding.secret_name {
        Some(secret) => format!("{}:secret:{secret}", binding.name),
        None => format!("{}:plain", binding.name),
    }
}

/// Changeset id and that the item waits for the user.
pub(super) fn format_request(id: kas_domain::ChangesetId) -> String {
    format!("changeset {id}\nwaiting for the user's approval")
}
