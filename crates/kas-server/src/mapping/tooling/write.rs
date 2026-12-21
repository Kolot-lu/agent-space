//! User MCP writes onto domain input. Values stay in the mapped input.

use super::view::{invalid, roles_from_names, server_name_in};
use crate::mapping::ids::parse_secret_id;
use kas_domain::{EnvBinding, EnvValue, McpServerInput, McpTransport, RoleFilter};
use kas_protocol::{
    ApiError, McpBindingWriteDto, McpServerWriteDto, McpTransportWriteDto, RoleFilterDto,
};

/// Maps a wire role filter onto the domain filter.
///
/// # Errors
/// Returns [`ApiError`] when a role name is invalid or the list is empty.
pub(crate) fn roles_in(roles: RoleFilterDto) -> Result<RoleFilter, ApiError> {
    match roles {
        RoleFilterDto::All => Ok(RoleFilter::All),
        RoleFilterDto::Roles { roles } => roles_from_names(roles),
    }
}

/// True when every binding omits both a value and a secret id.
#[must_use]
pub(crate) fn roles_only(input: &McpServerWriteDto) -> bool {
    bindings_of(&input.transport)
        .iter()
        .all(|binding| binding.value.is_none() && binding.secret.is_none())
}

/// Maps a user write onto domain input. Missing values become empty plains.
///
/// # Errors
/// Returns [`ApiError`] when a name, binding or secret id is invalid.
pub(crate) fn write_in(input: McpServerWriteDto) -> Result<McpServerInput, ApiError> {
    McpServerInput::new(
        server_name_in(input.name)?,
        transport_in(input.transport)?,
        roles_in(input.roles)?,
    )
    .map_err(|err| invalid(&err.to_string()))
}

fn transport_in(transport: McpTransportWriteDto) -> Result<McpTransport, ApiError> {
    match transport {
        McpTransportWriteDto::Stdio { command, args, env } => {
            let env = map_bindings(env, false)?;
            Ok(McpTransport::Stdio { command, args, env })
        }
        McpTransportWriteDto::Http { url, headers } => {
            let headers = map_bindings(headers, true)?;
            Ok(McpTransport::Http { url, headers })
        }
    }
}

fn map_bindings(
    bindings: Vec<McpBindingWriteDto>,
    header: bool,
) -> Result<Vec<EnvBinding>, ApiError> {
    bindings
        .into_iter()
        .map(|item| binding_in(item, header))
        .collect()
}

fn binding_in(binding: McpBindingWriteDto, header: bool) -> Result<EnvBinding, ApiError> {
    let value = match (binding.secret, binding.value) {
        (Some(id), _) => EnvValue::Secret {
            id: parse_secret_id(&id)?,
        },
        (None, Some(value)) => EnvValue::Plain {
            value: value.as_str().to_owned(),
        },
        (None, None) => EnvValue::Plain {
            value: String::new(),
        },
    };
    if header {
        EnvBinding::header(binding.name, value).map_err(|err| invalid(&err.to_string()))
    } else {
        EnvBinding::env(binding.name, value).map_err(|err| invalid(&err.to_string()))
    }
}

fn bindings_of(transport: &McpTransportWriteDto) -> &[McpBindingWriteDto] {
    match transport {
        McpTransportWriteDto::Stdio { env, .. } => env,
        McpTransportWriteDto::Http { headers, .. } => headers,
    }
}
