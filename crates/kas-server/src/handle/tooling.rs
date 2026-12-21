//! MCP-server settings UI commands. Values never appear in outcomes.

use super::{Handler, failure};
use crate::mapping;
use kas_app::ProjectScope;
use kas_domain::{ProjectId, ToolSource};
use kas_protocol::{
    CommandOutput, McpServerViewDto, McpServerWriteDto, Outcome, ProjectId as WireProjectId,
    RoleFilterDto,
};

impl Handler {
    pub(super) async fn list_mcp_servers(&self, project: WireProjectId) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.listed_views(id).await {
                Ok(servers) => Outcome::Success {
                    output: CommandOutput::McpServers { servers },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn add_mcp_server(
        &self,
        project: WireProjectId,
        input: McpServerWriteDto,
    ) -> Outcome {
        let input = match mapping::write_in(input) {
            Ok(input) => input,
            Err(error) => return Outcome::Failure { error },
        };
        let name = input.name().clone();
        self.with_project_id(project, |id| async move {
            match self
                .tooling
                .add_server(ProjectScope::Owner, id, input, ToolSource::User)
                .await
            {
                Ok(_) => self.server_named(id, &name).await,
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn update_mcp_server(
        &self,
        project: WireProjectId,
        id: String,
        input: McpServerWriteDto,
    ) -> Outcome {
        let roles_only = mapping::roles_only(&input);
        let name = match mapping::server_name_in(id) {
            Ok(name) => name,
            Err(error) => return Outcome::Failure { error },
        };
        let roles = match mapping::roles_in(input.roles.clone()) {
            Ok(roles) => roles,
            Err(error) => return Outcome::Failure { error },
        };
        let mapped = match mapping::write_in(input) {
            Ok(input) => input,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project, |project| async move {
            let result = if roles_only {
                self.apply_roles(project, &name, roles).await
            } else {
                self.tooling
                    .update_server(ProjectScope::Owner, project, mapped)
                    .await
                    .map(|_| ())
            };
            match result {
                Ok(()) => self.server_named(project, &name).await,
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn remove_mcp_server(&self, project: WireProjectId, id: String) -> Outcome {
        let name = match mapping::server_name_in(id) {
            Ok(name) => name,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project, |id| async move {
            super::mapped(
                self.tooling
                    .remove_server(ProjectScope::Owner, id, &name)
                    .await,
                |_| CommandOutput::Done,
            )
        })
        .await
    }

    pub(super) async fn set_mcp_server_enabled(
        &self,
        project: WireProjectId,
        id: String,
        enabled: bool,
    ) -> Outcome {
        let name = match mapping::server_name_in(id) {
            Ok(name) => name,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project, |project| async move {
            match self
                .tooling
                .set_server_enabled(ProjectScope::Owner, project, &name, enabled)
                .await
            {
                Ok(_) => self.server_named(project, &name).await,
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) fn list_mcp_catalog(&self) -> Outcome {
        Outcome::Success {
            output: CommandOutput::McpCatalog {
                entries: self
                    .tooling
                    .list_catalog()
                    .iter()
                    .map(mapping::catalog_entry)
                    .collect(),
            },
        }
    }

    pub(super) async fn parse_mcp_json(&self, project: WireProjectId, text: String) -> Outcome {
        self.with_project_id(project, |_id| async move {
            match self.tooling.parse_mcp_json(&text) {
                Ok(parsed) => Outcome::Success {
                    output: CommandOutput::McpJsonParsed {
                        parsed: mapping::parse_preview(&parsed),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn add_mcp_servers_from_json(
        &self,
        project: WireProjectId,
        text: String,
        roles: RoleFilterDto,
    ) -> Outcome {
        let roles = match mapping::roles_in(roles) {
            Ok(roles) => roles,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project, |id| async move {
            let names = match self.tooling.parse_mcp_json(&text) {
                Ok(parsed) => parsed
                    .into_iter()
                    .map(|item| item.input.name().clone())
                    .collect::<Vec<_>>(),
                Err(err) => return failure(err),
            };
            match self
                .tooling
                .add_from_json(ProjectScope::Owner, id, &text)
                .await
            {
                Ok(moved) => {
                    if let Err(err) = self.apply_json_roles(id, &names, roles).await {
                        return failure(err);
                    }
                    Outcome::Success {
                        output: CommandOutput::McpJsonAdded { moved },
                    }
                }
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn listed_views(&self, project: ProjectId) -> kas_app::AppResult<Vec<McpServerViewDto>> {
        let views = self
            .tooling
            .list_servers(ProjectScope::Owner, project)
            .await?;
        let vault_names = self.vault_names(project).await?;
        Ok(views
            .iter()
            .map(|view| {
                mapping::server_view(view, mapping::missing_secret_name(view, &vault_names))
            })
            .collect())
    }

    async fn vault_names(&self, project: ProjectId) -> kas_app::AppResult<Vec<String>> {
        Ok(self
            .secrets
            .list(project, None, None)
            .await?
            .into_iter()
            .map(|secret| secret.name().as_str().to_owned())
            .collect())
    }

    async fn server_named(&self, project: ProjectId, name: &kas_domain::McpServerName) -> Outcome {
        match self.listed_views(project).await {
            Ok(servers) => match servers
                .into_iter()
                .find(|server| server.name == name.as_str())
            {
                Some(server) => Outcome::Success {
                    output: CommandOutput::McpServer { server },
                },
                None => failure(kas_app::AppError::NotFound {
                    entity: "mcp server",
                    id: name.to_string(),
                }),
            },
            Err(err) => failure(err),
        }
    }

    async fn apply_roles(
        &self,
        project: ProjectId,
        name: &kas_domain::McpServerName,
        roles: kas_domain::RoleFilter,
    ) -> kas_app::AppResult<()> {
        let from = self.tooling.stored_roles(project, name).await?;
        self.tooling
            .set_server_roles(ProjectScope::Owner, project, name, &from, roles)
            .await
            .map(|_| ())
    }

    async fn apply_json_roles(
        &self,
        project: ProjectId,
        names: &[kas_domain::McpServerName],
        roles: kas_domain::RoleFilter,
    ) -> kas_app::AppResult<()> {
        if matches!(roles, kas_domain::RoleFilter::All) {
            return Ok(());
        }
        for name in names {
            self.apply_roles(project, name, roles.clone()).await?;
        }
        Ok(())
    }
}
