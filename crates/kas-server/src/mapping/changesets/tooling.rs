//! MCP-server change-kind mapping. Values never leave the domain config.

use crate::mapping::ids::parse_secret_id;
use kas_domain::{
    self as domain, EnvBinding, EnvValue, McpServerInput, McpServerName, McpTransport, RoleFilter,
    RoleName, SkillInput, SkillName, SkillSource,
};
use kas_protocol::{
    self as wire, ApiError, EnvBindingDto, ErrorCode, McpServerInputDto, McpTransportDto,
    RoleFilterDto, SkillInputDto, SkillSourceDto,
};

pub(super) fn input_out(input: &McpServerInput) -> McpServerInputDto {
    McpServerInputDto {
        name: input.name().as_str().to_owned(),
        transport: transport_out(input.transport()),
        roles: roles_out(input.roles()),
    }
}

pub(super) fn input_in(input: McpServerInputDto) -> Result<McpServerInput, ApiError> {
    McpServerInput::new(
        McpServerName::new(input.name).map_err(|err| invalid(&err))?,
        transport_in(input.transport)?,
        roles_in(input.roles)?,
    )
    .map_err(|err| invalid(&err))
}

pub(super) fn roles_out(roles: &RoleFilter) -> RoleFilterDto {
    match roles {
        RoleFilter::All => RoleFilterDto::All,
        RoleFilter::Roles(roles) => RoleFilterDto::Roles {
            roles: roles.iter().map(|role| role.as_str().to_owned()).collect(),
        },
    }
}

pub(super) fn roles_in(roles: RoleFilterDto) -> Result<RoleFilter, ApiError> {
    match roles {
        RoleFilterDto::All => Ok(RoleFilter::All),
        RoleFilterDto::Roles { roles } => {
            let parsed = roles
                .into_iter()
                .map(|role| RoleName::new(role).map_err(|err| invalid(&err)))
                .collect::<Result<Vec<_>, _>>()?;
            RoleFilter::new(RoleFilter::Roles(parsed)).map_err(|err| invalid(&err))
        }
    }
}

pub(super) fn server_name_in(name: String) -> Result<McpServerName, ApiError> {
    McpServerName::new(name).map_err(|err| invalid(&err))
}

pub(super) fn skill_name_in(name: String) -> Result<SkillName, ApiError> {
    SkillName::new(name).map_err(|err| invalid(&err))
}

pub(super) fn skill_input_out(input: &SkillInput) -> SkillInputDto {
    SkillInputDto {
        name: input.name().as_str().to_owned(),
        source: skill_source_out(input.source()),
        roles: roles_out(input.roles()),
    }
}

pub(super) fn skill_input_in(input: SkillInputDto) -> Result<SkillInput, ApiError> {
    SkillInput::new(
        skill_name_in(input.name)?,
        skill_source_in(input.source),
        roles_in(input.roles)?,
    )
    .map_err(|err| invalid(&err))
}

fn skill_source_out(source: &SkillSource) -> SkillSourceDto {
    match source {
        SkillSource::Folder { path } => SkillSourceDto::Folder { path: path.clone() },
        SkillSource::Git { url, rev } => SkillSourceDto::Git {
            url: url.clone(),
            rev: rev.clone(),
        },
        SkillSource::Repo { path } => SkillSourceDto::Repo { path: path.clone() },
    }
}

fn skill_source_in(source: SkillSourceDto) -> SkillSource {
    match source {
        SkillSourceDto::Folder { path } => SkillSource::Folder { path },
        SkillSourceDto::Git { url, rev } => SkillSource::Git { url, rev },
        SkillSourceDto::Repo { path } => SkillSource::Repo { path },
    }
}

fn transport_out(transport: &McpTransport) -> McpTransportDto {
    match transport {
        McpTransport::Stdio { command, args, env } => McpTransportDto::Stdio {
            command: command.clone(),
            args: args.clone(),
            env: env.iter().map(binding_out).collect(),
        },
        McpTransport::Http { url, headers } => McpTransportDto::Http {
            url: url.clone(),
            headers: headers.iter().map(binding_out).collect(),
        },
    }
}

fn transport_in(transport: McpTransportDto) -> Result<McpTransport, ApiError> {
    match transport {
        McpTransportDto::Stdio { command, args, env } => Ok(McpTransport::Stdio {
            command,
            args,
            env: env
                .into_iter()
                .map(|item| binding_in(item, false))
                .collect::<Result<_, _>>()?,
        }),
        McpTransportDto::Http { url, headers } => Ok(McpTransport::Http {
            url,
            headers: headers
                .into_iter()
                .map(|item| binding_in(item, true))
                .collect::<Result<_, _>>()?,
        }),
    }
}

fn binding_out(binding: &EnvBinding) -> EnvBindingDto {
    match binding.value() {
        EnvValue::Plain { .. } => EnvBindingDto {
            name: binding.name().to_owned(),
            secret: None,
            secret_name: None,
        },
        EnvValue::Secret { id } => EnvBindingDto {
            name: binding.name().to_owned(),
            secret: Some(wire::SecretId::new(id.to_string())),
            secret_name: None,
        },
    }
}

fn binding_in(binding: EnvBindingDto, header: bool) -> Result<EnvBinding, ApiError> {
    let value = match binding.secret {
        Some(id) => EnvValue::Secret {
            id: parse_secret_id(&id)?,
        },
        None => EnvValue::Plain {
            value: String::new(),
        },
    };
    if header {
        EnvBinding::header(binding.name, value).map_err(|err| invalid(&err))
    } else {
        EnvBinding::env(binding.name, value).map_err(|err| invalid(&err))
    }
}

fn invalid(err: &domain::DomainError) -> ApiError {
    ApiError {
        code: ErrorCode::BadRequest,
        message: err.to_string(),
    }
}
