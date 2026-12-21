//! User mutations, secret moves, and changeset apply helpers.

use super::service::ToolingService;
use super::vault::reject_own;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{
    McpServerConfig, McpServerId, McpServerInput, McpServerName, ProjectId, RoleFilter, ToolSource,
};

impl ToolingService {
    /// Adds a server immediately. Secret-looking plain values move into the vault.
    ///
    /// # Errors
    /// `kas` name, duplicate name, validation, or storage failures.
    pub async fn add_server(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        input: McpServerInput,
        source: ToolSource,
    ) -> AppResult<(McpServerConfig, Vec<String>)> {
        self.require_project(scope, project).await?;
        reject_own(input.name())?;
        let (input, moved) = self.vault_secrets(scope, project, input).await?;
        let config = McpServerConfig::new(
            McpServerId::from_uuid(self.deps.ids.next_uuid()),
            project,
            input,
            true,
            source,
            self.deps.clock.now(),
        )
        .map_err(AppError::from)?;
        self.persist(&config).await?;
        Ok((config, moved))
    }

    /// Replaces transport and roles of a stored server.
    ///
    /// # Errors
    /// Missing server, `kas` name, validation, or storage failures.
    pub async fn update_server(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        input: McpServerInput,
    ) -> AppResult<(McpServerConfig, Vec<String>)> {
        self.require_project(scope, project).await?;
        reject_own(input.name())?;
        let current = self.owned_named(scope, project, input.name()).await?;
        let (input, moved) = self.vault_secrets(scope, project, input).await?;
        let config = rewrite(&current, input, current.enabled())?;
        self.persist(&config).await?;
        Ok((config, moved))
    }

    /// Deletes a stored server.
    ///
    /// # Errors
    /// Missing server or storage failures.
    pub async fn remove_server(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        name: &McpServerName,
    ) -> AppResult<McpServerConfig> {
        let current = self.owned_named(scope, project, name).await?;
        self.repo.delete_server(current.id()).await?;
        self.publish(project);
        Ok(current)
    }

    /// Sets the enabled flag of a stored server.
    ///
    /// # Errors
    /// Missing server or storage failures.
    pub async fn set_server_enabled(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        name: &McpServerName,
        enabled: bool,
    ) -> AppResult<McpServerConfig> {
        let current = self.owned_named(scope, project, name).await?;
        let input = input_of(&current)?;
        self.persist(&rewrite(&current, input, enabled)?).await?;
        Ok(current)
    }

    /// Parses pasted JSON, moves secrets, and adds each server.
    ///
    /// # Errors
    /// Parse, `kas` name, duplicate, or storage failures.
    pub async fn add_from_json(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        text: &str,
    ) -> AppResult<Vec<String>> {
        let parsed = self.parse_mcp_json(text)?;
        let mut moved = Vec::new();
        for item in parsed {
            let (_, keys) = self
                .add_server(scope, project, item.input, ToolSource::User)
                .await?;
            moved.extend(keys);
        }
        Ok(moved)
    }

    /// Moves secret-looking plains into the vault. Used for user-authored proposals.
    ///
    /// # Errors
    /// Validation or vault failures.
    pub async fn sanitize_input(
        &self,
        project: ProjectId,
        input: McpServerInput,
    ) -> AppResult<McpServerInput> {
        reject_own(input.name())?;
        Ok(self
            .vault_secrets(ProjectScope::Project(project), project, input)
            .await?
            .0)
    }

    /// Rejects agent proposals that carry secret-looking plain values.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] when a binding looks secret.
    pub(crate) fn reject_proposal_secrets(input: &McpServerInput) -> AppResult<()> {
        reject_own(input.name())?;
        if super::parse::secret_keys(input.transport()).is_empty() {
            return Ok(());
        }
        Err(AppError::Validation(
            "MCP proposals must reference a vault secret id (`EnvValue::Secret`) or leave the value for the user".into(),
        ))
    }

    /// Roles stored for `name`. Used to fill `SetMcpServerRoles.from` at propose.
    ///
    /// # Errors
    /// Missing server or storage failures.
    pub async fn stored_roles(
        &self,
        project: ProjectId,
        name: &McpServerName,
    ) -> AppResult<RoleFilter> {
        Ok(self.find_named(project, name).await?.roles().clone())
    }

    /// Replaces roles when the stored filter still equals `from`.
    ///
    /// # Errors
    /// Missing server, stale `from`, or storage failures.
    pub async fn set_server_roles(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        name: &McpServerName,
        from: &RoleFilter,
        roles: RoleFilter,
    ) -> AppResult<McpServerConfig> {
        let current = self.owned_named(scope, project, name).await?;
        if current.roles() != from {
            return Err(AppError::Validation(
                "stored MCP server roles no longer match `from`".into(),
            ));
        }
        let input = McpServerInput::new(current.name().clone(), current.transport().clone(), roles)
            .map_err(AppError::from)?;
        self.persist(&rewrite(&current, input, current.enabled())?)
            .await?;
        Ok(current)
    }

    /// Writes a previously removed config back. Used by undo.
    ///
    /// # Errors
    /// Duplicate name or storage failures.
    pub async fn restore_server(
        &self,
        scope: ProjectScope,
        config: McpServerConfig,
    ) -> AppResult<()> {
        self.require_project(scope, config.project()).await?;
        scope.check_ref(&config)?;
        reject_own(config.name())?;
        self.persist(&config).await
    }

    async fn owned_named(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        name: &McpServerName,
    ) -> AppResult<McpServerConfig> {
        self.require_project(scope, project).await?;
        let current = self.find_named(project, name).await?;
        scope.check_ref(&current)?;
        Ok(current)
    }

    async fn persist(&self, config: &McpServerConfig) -> AppResult<()> {
        self.repo.save_server(config).await?;
        self.publish(config.project());
        Ok(())
    }
}

fn input_of(current: &McpServerConfig) -> AppResult<McpServerInput> {
    McpServerInput::new(
        current.name().clone(),
        current.transport().clone(),
        current.roles().clone(),
    )
    .map_err(AppError::from)
}

fn rewrite(
    current: &McpServerConfig,
    input: McpServerInput,
    enabled: bool,
) -> AppResult<McpServerConfig> {
    McpServerConfig::new(
        current.id(),
        current.project(),
        input,
        enabled,
        current.source().clone(),
        current.created_at(),
    )
    .map_err(AppError::from)
}
