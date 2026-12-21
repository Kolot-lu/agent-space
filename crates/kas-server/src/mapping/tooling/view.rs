//! Listed MCP servers onto wire views. Values never appear.

use kas_app::{EnvBindingView, McpServerView, ParsedServer, TransportView};
use kas_domain::{McpServerName, RoleFilter, RoleName, ToolSource};
use kas_protocol::{
    ApiError, EnvBindingDto, ErrorCode, McpJsonParseDto, McpParsedServerDto, McpServerSourceDto,
    McpServerViewDto, McpTransportDto, RoleFilterDto,
};

/// Parses a wire server name.
///
/// # Errors
/// Returns [`ErrorCode::BadRequest`] when the name fails domain rules.
pub(crate) fn server_name_in(name: String) -> Result<McpServerName, ApiError> {
    McpServerName::new(name).map_err(|err| invalid(&err.to_string()))
}

/// Maps a service view onto the wire DTO.
#[must_use]
pub(crate) fn server_view(
    view: &McpServerView,
    missing_secret_name: Option<String>,
) -> McpServerViewDto {
    let name = view.name.as_str().to_owned();
    McpServerViewDto {
        id: name.clone(),
        name,
        transport: transport_view(&view.transport),
        roles: roles_out(&view.roles),
        enabled: view.enabled,
        source: source_out(&view.source),
        missing_secret: missing_secret_name.is_some(),
        missing_secret_name,
    }
}

/// Vault name of the first stored secret binding that can no longer be resolved.
#[must_use]
pub(crate) fn missing_secret_name(view: &McpServerView, vault_names: &[String]) -> Option<String> {
    if matches!(view.source, ToolSource::Repo { .. }) {
        return None;
    }
    bindings_of(&view.transport).iter().find_map(|binding| {
        if binding.secret_name.is_some() || !looks_secret_name(&binding.name) {
            return None;
        }
        let name = vault_name(&view.name, &binding.name);
        if vault_names.iter().any(|stored| stored == &name) {
            None
        } else {
            Some(name)
        }
    })
}

/// Parse preview without values.
#[must_use]
pub(crate) fn parse_preview(parsed: &[ParsedServer]) -> McpJsonParseDto {
    let mut vault_keys = Vec::new();
    let servers = parsed
        .iter()
        .map(|item| {
            vault_keys.extend(item.secret_keys.iter().cloned());
            McpParsedServerDto {
                name: item.input.name().as_str().to_owned(),
                transport: transport_from_input(item.input.transport()),
                secret_keys: item.secret_keys.clone(),
            }
        })
        .collect();
    vault_keys.sort();
    vault_keys.dedup();
    McpJsonParseDto {
        servers,
        vault_keys,
    }
}

fn transport_view(transport: &TransportView) -> McpTransportDto {
    match transport {
        TransportView::Stdio { command, args, env } => McpTransportDto::Stdio {
            command: command.clone(),
            args: args.clone(),
            env: env.iter().map(binding_view).collect(),
        },
        TransportView::Http { url, headers } => McpTransportDto::Http {
            url: url.clone(),
            headers: headers.iter().map(binding_view).collect(),
        },
    }
}

fn transport_from_input(transport: &kas_domain::McpTransport) -> McpTransportDto {
    match transport {
        kas_domain::McpTransport::Stdio { command, args, env } => McpTransportDto::Stdio {
            command: command.clone(),
            args: args.clone(),
            env: env
                .iter()
                .map(|binding| named_binding(binding.name()))
                .collect(),
        },
        kas_domain::McpTransport::Http { url, headers } => McpTransportDto::Http {
            url: url.clone(),
            headers: headers
                .iter()
                .map(|binding| named_binding(binding.name()))
                .collect(),
        },
    }
}

fn binding_view(binding: &EnvBindingView) -> EnvBindingDto {
    EnvBindingDto {
        name: binding.name.clone(),
        secret: None,
        secret_name: binding.secret_name.clone(),
    }
}

fn named_binding(name: &str) -> EnvBindingDto {
    EnvBindingDto {
        name: name.to_owned(),
        secret: None,
        secret_name: None,
    }
}

fn bindings_of(transport: &TransportView) -> &[EnvBindingView] {
    match transport {
        TransportView::Stdio { env, .. } => env,
        TransportView::Http { headers, .. } => headers,
    }
}

fn source_out(source: &ToolSource) -> McpServerSourceDto {
    match source {
        ToolSource::User => McpServerSourceDto::User,
        ToolSource::Catalog { entry } => McpServerSourceDto::Catalog {
            entry: entry.clone(),
        },
        ToolSource::Repo { path } => McpServerSourceDto::Repo { path: path.clone() },
    }
}

pub(super) fn roles_out(roles: &RoleFilter) -> RoleFilterDto {
    let RoleFilter::Roles(names) = roles else {
        return RoleFilterDto::All;
    };
    RoleFilterDto::Roles {
        roles: names
            .iter()
            .map(RoleName::as_str)
            .map(str::to_owned)
            .collect(),
    }
}

fn looks_secret_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.contains("KEY")
        || upper.contains("TOKEN")
        || upper.contains("SECRET")
        || upper.contains("PASSWORD")
}

fn vault_name(server: &McpServerName, env_name: &str) -> String {
    let mut name = server.as_str().to_ascii_uppercase();
    name.push('_');
    name.push_str(&env_name.to_ascii_uppercase());
    name.replace('-', "_")
}

pub(super) fn invalid(message: &str) -> ApiError {
    ApiError {
        code: ErrorCode::BadRequest,
        message: message.to_owned(),
    }
}

pub(super) fn roles_from_names(roles: Vec<String>) -> Result<RoleFilter, ApiError> {
    let parsed = roles
        .into_iter()
        .map(|role| RoleName::new(role).map_err(|err| invalid(&err.to_string())))
        .collect::<Result<Vec<_>, _>>()?;
    RoleFilter::new(RoleFilter::Roles(parsed)).map_err(|err| invalid(&err.to_string()))
}
