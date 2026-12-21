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
                    roles: None,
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

/// Vault secret name for a binding: `<SERVER>_<ENV>`, unless `<ENV>` already
/// equals `<SERVER>` or starts with `<SERVER>_`.
pub(super) fn vault_name(server: &McpServerName, env_name: &str) -> AppResult<SecretName> {
    SecretName::new(vault_label(server, env_name)).map_err(AppError::from)
}

/// Expected vault name of the first unresolved secret-looking binding.
pub(super) fn listed_missing_secret(
    view: &super::view::McpServerView,
    vault_names: &[String],
) -> AppResult<Option<String>> {
    if matches!(view.source, kas_domain::ToolSource::Repo { .. }) {
        return Ok(None);
    }
    for binding in view.transport.bindings() {
        if binding.secret_name.is_some() || !super::parse::looks_secret_name(&binding.name) {
            continue;
        }
        let name = vault_name(&view.name, &binding.name)?;
        if !vault_names.iter().any(|stored| stored == name.as_str()) {
            return Ok(Some(name.as_str().to_owned()));
        }
    }
    Ok(None)
}

fn vault_label(server: &McpServerName, env_name: &str) -> String {
    let server = env_token(server.as_str());
    let env = env_token(env_name);
    if env == server || env.starts_with(&format!("{server}_")) {
        env
    } else {
        format!("{server}_{env}")
    }
}

fn env_token(name: &str) -> String {
    name.to_ascii_uppercase().replace('-', "_")
}

fn binding_value(transport: &McpTransport, name: &str) -> AppResult<EnvValue> {
    super::parse::bindings_of(transport)
        .iter()
        .find(|binding| binding.name() == name)
        .map(|binding| binding.value().clone())
        .ok_or_else(|| AppError::Validation(format!("missing MCP binding `{name}`")))
}

#[cfg(test)]
mod tests {
    use super::vault_name;
    use kas_domain::McpServerName;

    fn named(server: &str, env: &str) -> String {
        let server = McpServerName::new(server).expect("server");
        vault_name(&server, env).expect("vault").as_str().to_owned()
    }

    #[test]
    fn vault_name_skips_a_doubled_server_prefix() {
        assert_eq!(
            named("github", "GITHUB_PERSONAL_ACCESS_TOKEN"),
            "GITHUB_PERSONAL_ACCESS_TOKEN"
        );
        assert_eq!(named("sentry", "AUTH_TOKEN"), "SENTRY_AUTH_TOKEN");
        assert_eq!(named("my-db", "MY_DB"), "MY_DB");
        assert_eq!(named("my-db", "PASSWORD"), "MY_DB_PASSWORD");
        assert_eq!(named("git", "GITHUB_TOKEN"), "GIT_GITHUB_TOKEN");
    }
}
