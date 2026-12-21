//! Compact text for MCP server listings. Secret values are never included.

use kas_app::{EnvBindingView, McpServerView, SkillView, TransportView};
use kas_domain::{RoleFilter, SkillSource, ToolSource};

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

pub(super) fn roles_label(roles: &RoleFilter) -> String {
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

/// One line per skill: name, description, roles, enabled, source kind, library.
pub(super) fn format_skills(skills: &[SkillView]) -> String {
    if skills.is_empty() {
        return "(no skills)".into();
    }
    skills
        .iter()
        .map(format_skill)
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_skill(skill: &SkillView) -> String {
    format!(
        "{} — {} roles={} enabled={} source={} {}",
        skill.name.as_str(),
        skill.description,
        roles_label(&skill.roles),
        skill.enabled,
        skill_source_kind(&skill.source),
        if skill.global { "global" } else { "project" }
    )
}

fn skill_source_kind(source: &SkillSource) -> &'static str {
    match source {
        SkillSource::Folder { .. } => "folder",
        SkillSource::Git { .. } => "git",
        SkillSource::Repo { .. } => "repo",
    }
}
