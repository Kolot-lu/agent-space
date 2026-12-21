//! Builds an agent `AddMcpServer` input from catalog or JSON plus a secret-name mapping.

use super::catalog::list_catalog;
use super::parse::{bindings_of, parse_mcp_json, secret_keys};
use super::service::{ToolingService, rebuild_input, replace_binding};
use super::vault::reject_own;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{
    EnvBinding, EnvValue, McpServerInput, McpServerName, McpTransport, ProjectId, RoleFilter,
    SecretName,
};
use std::collections::BTreeMap;

/// Coordinator request for one MCP server. Values never appear here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpRequest {
    /// Rename the catalog or JSON server.
    pub name: Option<String>,
    /// Catalog entry id.
    pub catalog: Option<String>,
    /// Pasted MCP JSON for one server.
    pub json: Option<String>,
    /// Roles that receive the server.
    pub roles: RoleFilter,
    /// Env or header name → existing project secret name.
    pub secrets: BTreeMap<String, String>,
}

impl ToolingService {
    /// Builds a proposal input. Rejects plain secrets and unmapped required catalog env.
    ///
    /// # Errors
    /// Validation, missing secrets the user must create, or a reserved name.
    pub async fn input_for_request(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        request: McpRequest,
    ) -> AppResult<McpServerInput> {
        self.require_project(scope, project).await?;
        let (mut input, required) = source_input(&request)?;
        let name = request
            .name
            .clone()
            .unwrap_or_else(|| input.name().as_str().to_owned());
        input = rename(&input, &name, request.roles.clone())?;
        reject_own(input.name())?;
        require_mapped(input.name(), &required, &request.secrets)?;
        input = self
            .bind_request_secrets(project, input, &request.secrets)
            .await?;
        reject_plain_secrets(&input)?;
        Ok(input)
    }

    async fn bind_request_secrets(
        &self,
        project: ProjectId,
        mut input: McpServerInput,
        secrets: &BTreeMap<String, String>,
    ) -> AppResult<McpServerInput> {
        let mut missing = Vec::new();
        for (binding, secret_name) in secrets {
            let name = SecretName::new(secret_name.clone()).map_err(AppError::from)?;
            let Some(id) = self.find_secret(project, &name).await? else {
                missing.push(secret_name.clone());
                continue;
            };
            let transport = put_binding(input.transport(), binding, &EnvValue::Secret { id })?;
            input = rebuild_input(&input, transport)?;
        }
        if missing.is_empty() {
            Ok(input)
        } else {
            Err(create_secrets_err(&missing))
        }
    }
}

fn source_input(request: &McpRequest) -> AppResult<(McpServerInput, Vec<String>)> {
    match (request.catalog.as_deref(), request.json.as_deref()) {
        (Some(id), None) => catalog_input(id, request.roles.clone()),
        (None, Some(text)) => json_input(text, request.roles.clone()),
        _ => Err(AppError::Validation(
            "request_mcp_server needs exactly one of catalog or json".into(),
        )),
    }
}

fn catalog_input(id: &str, roles: RoleFilter) -> AppResult<(McpServerInput, Vec<String>)> {
    let entry = list_catalog()
        .iter()
        .find(|item| item.id == id)
        .ok_or_else(|| AppError::Validation(format!("unknown MCP catalog entry `{id}`")))?;
    let input = McpServerInput::new(
        McpServerName::new(entry.id).map_err(AppError::from)?,
        entry.transport.clone(),
        roles,
    )
    .map_err(AppError::from)?;
    Ok((
        input,
        entry
            .required_env
            .iter()
            .map(|name| (*name).to_owned())
            .collect(),
    ))
}

fn json_input(text: &str, roles: RoleFilter) -> AppResult<(McpServerInput, Vec<String>)> {
    let parsed = parse_mcp_json(text)?;
    if parsed.len() != 1 {
        return Err(AppError::Validation(
            "MCP JSON must contain exactly one server".into(),
        ));
    }
    let input = McpServerInput::new(
        parsed[0].input.name().clone(),
        parsed[0].input.transport().clone(),
        roles,
    )
    .map_err(AppError::from)?;
    Ok((input, Vec::new()))
}

fn rename(input: &McpServerInput, name: &str, roles: RoleFilter) -> AppResult<McpServerInput> {
    McpServerInput::new(
        McpServerName::new(name).map_err(AppError::from)?,
        input.transport().clone(),
        roles,
    )
    .map_err(AppError::from)
}

fn require_mapped(
    server: &McpServerName,
    required: &[String],
    secrets: &BTreeMap<String, String>,
) -> AppResult<()> {
    let missing: Vec<String> = required
        .iter()
        .filter(|name| !secrets.contains_key(name.as_str()))
        .map(|name| suggested_secret(server, name))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(create_secrets_err(&missing))
    }
}

fn suggested_secret(server: &McpServerName, env_name: &str) -> String {
    format!(
        "{}_{}",
        server.as_str().to_ascii_uppercase().replace('-', "_"),
        env_name.to_ascii_uppercase().replace('-', "_")
    )
}

fn create_secrets_err(names: &[String]) -> AppError {
    AppError::Validation(format!("create these secrets first: {}", names.join(", ")))
}

fn reject_plain_secrets(input: &McpServerInput) -> AppResult<()> {
    if secret_keys(input.transport()).is_empty() {
        Ok(())
    } else {
        Err(AppError::Validation(
            "MCP requests must not include secret values; map existing secret names instead".into(),
        ))
    }
}

fn put_binding(transport: &McpTransport, name: &str, value: &EnvValue) -> AppResult<McpTransport> {
    if bindings_of(transport)
        .iter()
        .any(|binding| binding.name() == name)
    {
        return replace_binding(transport, name, value);
    }
    match transport {
        McpTransport::Stdio { command, args, env } => {
            let mut env = env.clone();
            env.push(EnvBinding::env(name, value.clone()).map_err(AppError::from)?);
            Ok(McpTransport::Stdio {
                command: command.clone(),
                args: args.clone(),
                env,
            })
        }
        McpTransport::Http { url, headers } => {
            let mut headers = headers.clone();
            headers.push(EnvBinding::header(name, value.clone()).map_err(AppError::from)?);
            Ok(McpTransport::Http {
                url: url.clone(),
                headers,
            })
        }
    }
}
