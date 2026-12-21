//! Move secret-looking MCP values into the vault.

use super::service::{ToolingService, rebuild_input, replace_binding};
use crate::ports::OWN_MCP_SERVER;
use crate::services::NewSecret;
use crate::{AppError, AppResult};
use kas_domain::{
    EnvValue, McpServerInput, McpServerName, McpTransport, ProjectId, SecretEnv, SecretName,
    SecretScope, SecretValue,
};

impl ToolingService {
    pub(super) async fn vault_secrets(
        &self,
        scope: crate::ProjectScope,
        project: ProjectId,
        mut input: McpServerInput,
    ) -> AppResult<(McpServerInput, Vec<String>)> {
        let mut moved = Vec::new();
        let keys = super::parse::secret_keys(input.transport());
        for key in keys {
            let EnvValue::Plain { value } = binding_value(input.transport(), &key)? else {
                continue;
            };
            let id = self
                .store_moved_secret(scope, project, input.name(), &key, value)
                .await?;
            let transport = replace_binding(input.transport(), &key, &EnvValue::Secret { id })?;
            input = rebuild_input(&input, transport)?;
            moved.push(key);
        }
        Ok((input, moved))
    }

    async fn store_moved_secret(
        &self,
        scope: crate::ProjectScope,
        project: ProjectId,
        server: &McpServerName,
        env_name: &str,
        value: String,
    ) -> AppResult<kas_domain::SecretId> {
        let name = vault_name(server, env_name)?;
        let secret_value = SecretValue::new(value).map_err(AppError::from)?;
        if let Some(existing) = self.find_secret(project, &name).await? {
            self.secrets
                .update(scope, existing, None, Some(secret_value))
                .await?;
            return Ok(existing);
        }
        let secret = self
            .secrets
            .create(
                project,
                NewSecret {
                    name,
                    description: format!("MCP {server} {env_name}"),
                    scope: SecretScope::Project,
                    env: SecretEnv::default_env(),
                },
                secret_value,
            )
            .await?;
        Ok(secret.id())
    }

    pub(super) async fn find_secret(
        &self,
        project: ProjectId,
        name: &SecretName,
    ) -> AppResult<Option<kas_domain::SecretId>> {
        Ok(self
            .secrets
            .list(project, None, None)
            .await?
            .into_iter()
            .find(|secret| secret.name() == name)
            .map(|secret| secret.id()))
    }
}

pub(super) fn reject_own(name: &McpServerName) -> AppResult<()> {
    if name.as_str() == OWN_MCP_SERVER {
        Err(AppError::Validation(
            "MCP server name `kas` is reserved".into(),
        ))
    } else {
        Ok(())
    }
}

fn vault_name(server: &McpServerName, env_name: &str) -> AppResult<SecretName> {
    let raw = format!(
        "{}_{}",
        server.as_str().to_ascii_uppercase().replace('-', "_"),
        env_name.to_ascii_uppercase().replace('-', "_")
    );
    SecretName::new(raw).map_err(AppError::from)
}

fn binding_value(transport: &McpTransport, name: &str) -> AppResult<EnvValue> {
    super::parse::bindings_of(transport)
        .iter()
        .find(|binding| binding.name() == name)
        .map(|binding| binding.value().clone())
        .ok_or_else(|| AppError::Validation(format!("missing MCP binding `{name}`")))
}
