//! [`ToolingService`] construction, listing, parse-and-add, and launch resolution.

use super::catalog::{CatalogEntry, list_catalog};
use super::launch::LaunchServers;
use super::parse::{ParsedServer, bindings_of, parse_mcp_json};
use super::repo::read_repo_servers;
use super::view::{EnvBindingView, McpServerView, TransportView};
use crate::ports::{RepoFiles, SkillFiles, ToolingRepo};
use crate::services::SecretsService;
use crate::services::lookup::load_project;
use crate::{AppError, AppEvent, AppResult, Deps, ProjectScope};
use kas_domain::{
    EnvBinding, EnvValue, McpServerConfig, McpServerInput, McpServerName, McpTransport, ProjectId,
    RoleName, ToolSource,
};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

/// Lists, stores and resolves project MCP servers.
#[derive(Clone)]
pub struct ToolingService {
    pub(super) deps: Deps,
    pub(super) repo: Arc<dyn ToolingRepo>,
    pub(super) files: Arc<dyn RepoFiles>,
    pub(super) secrets: Arc<SecretsService>,
    pub(super) skill_files: Arc<dyn SkillFiles>,
    pub(super) data_dir: PathBuf,
}

impl ToolingService {
    /// Builds the service over shared deps, tooling storage, repo files, secrets and skill files.
    #[must_use]
    pub fn new(
        deps: Deps,
        repo: Arc<dyn ToolingRepo>,
        files: Arc<dyn RepoFiles>,
        secrets: Arc<SecretsService>,
        skill_files: Arc<dyn SkillFiles>,
        data_dir: PathBuf,
    ) -> Self {
        Self {
            deps,
            repo,
            files,
            secrets,
            skill_files,
            data_dir,
        }
    }

    /// Skill file store used to copy, read and materialize skill folders.
    #[must_use]
    pub fn skill_files(&self) -> Arc<dyn SkillFiles> {
        Arc::clone(&self.skill_files)
    }

    /// Built-in catalog.
    #[must_use]
    pub fn list_catalog(&self) -> &'static [CatalogEntry] {
        list_catalog()
    }

    /// Parses pasted MCP JSON. Does not write the vault.
    ///
    /// # Errors
    /// Returns validation failures from the parser.
    pub fn parse_mcp_json(&self, text: &str) -> AppResult<Vec<ParsedServer>> {
        parse_mcp_json(text)
    }

    /// Stored servers plus repo-file servers. Stored config wins on a name clash.
    ///
    /// # Errors
    /// Foreign or missing project, or storage / file failures.
    pub async fn list_servers(
        &self,
        scope: ProjectScope,
        project: ProjectId,
    ) -> AppResult<Vec<McpServerView>> {
        let loaded = self.require_project(scope, project).await?;
        let stored = self.repo.list_servers(project).await?;
        let mut views = Vec::new();
        let mut seen = HashSet::new();
        for server in &stored {
            seen.insert(server.name().clone());
            views.push(self.view_of_config(server).await?);
        }
        for item in read_repo_servers(self.files.as_ref(), &loaded).await? {
            if item.parsed.input.name().as_str() == crate::ports::OWN_MCP_SERVER {
                continue;
            }
            if seen.insert(item.parsed.input.name().clone()) {
                views.push(view_of_parsed(&item.parsed, item.source));
            }
        }
        views.sort_by(|left, right| left.name.cmp(&right.name));
        self.fill_missing_secrets(project, &mut views).await?;
        Ok(views)
    }

    async fn fill_missing_secrets(
        &self,
        project: ProjectId,
        views: &mut [McpServerView],
    ) -> AppResult<()> {
        let vault_names = self
            .secrets
            .list(project, None, None)
            .await?
            .into_iter()
            .map(|secret| secret.name().as_str().to_owned())
            .collect::<Vec<_>>();
        for view in views {
            view.missing_secret_name = super::vault::listed_missing_secret(view, &vault_names)?;
        }
        Ok(())
    }

    /// Enabled servers whose roles match, with secrets resolved. Missing secrets skip the server.
    ///
    /// # Errors
    /// Foreign or missing project, or storage / file failures.
    pub async fn servers_for_launch(
        &self,
        scope: ProjectScope,
        project: ProjectId,
        role: &RoleName,
    ) -> AppResult<LaunchServers> {
        let loaded = self.require_project(scope, project).await?;
        let stored = self.repo.list_servers(project).await?;
        let repo_items = read_repo_servers(self.files.as_ref(), &loaded).await?;
        self.collect_launch(project, role, stored, repo_items).await
    }

    pub(super) async fn require_project(
        &self,
        scope: ProjectScope,
        project: ProjectId,
    ) -> AppResult<kas_domain::Project> {
        if !scope.allows(project) {
            return Err(AppError::NotFound {
                entity: "project",
                id: project.to_string(),
            });
        }
        load_project(&self.deps, project).await
    }

    pub(super) async fn find_named(
        &self,
        project: ProjectId,
        name: &McpServerName,
    ) -> AppResult<McpServerConfig> {
        self.repo
            .list_servers(project)
            .await?
            .into_iter()
            .find(|server| server.name() == name)
            .ok_or_else(|| AppError::NotFound {
                entity: "mcp server",
                id: name.to_string(),
            })
    }

    pub(super) fn publish(&self, project: ProjectId) {
        self.deps.bus.publish(AppEvent::ToolingChanged { project });
    }

    async fn view_of_config(&self, server: &McpServerConfig) -> AppResult<McpServerView> {
        let names = self
            .binding_views(server.project(), server.transport())
            .await?;
        Ok(McpServerView {
            name: server.name().clone(),
            transport: TransportView::from_transport(server.transport(), &names),
            roles: server.roles().clone(),
            enabled: server.enabled(),
            source: server.source().clone(),
            missing_secret_name: None,
        })
    }

    async fn binding_views(
        &self,
        project: ProjectId,
        transport: &McpTransport,
    ) -> AppResult<Vec<EnvBindingView>> {
        let mut views = Vec::new();
        for binding in bindings_of(transport) {
            views.push(EnvBindingView {
                name: binding.name().to_owned(),
                secret_name: self.secret_name(project, binding).await?,
            });
        }
        Ok(views)
    }

    async fn secret_name(
        &self,
        project: ProjectId,
        binding: &EnvBinding,
    ) -> AppResult<Option<String>> {
        let EnvValue::Secret { id } = binding.value() else {
            return Ok(None);
        };
        Ok(self
            .secrets
            .secret_meta(*id)
            .await?
            .filter(|secret| secret.project() == project)
            .map(|secret| secret.name().to_string()))
    }
}

fn view_of_parsed(parsed: &ParsedServer, source: ToolSource) -> McpServerView {
    let names = bindings_of(parsed.input.transport())
        .iter()
        .map(|binding| EnvBindingView {
            name: binding.name().to_owned(),
            secret_name: None,
        })
        .collect::<Vec<_>>();
    McpServerView {
        name: parsed.input.name().clone(),
        transport: TransportView::from_transport(parsed.input.transport(), &names),
        roles: parsed.input.roles().clone(),
        enabled: true,
        source,
        missing_secret_name: None,
    }
}

/// Rebuilds an input after replacing bindings.
pub(super) fn rebuild_input(
    input: &McpServerInput,
    transport: McpTransport,
) -> AppResult<McpServerInput> {
    McpServerInput::new(input.name().clone(), transport, input.roles().clone())
        .map_err(AppError::from)
}

/// Replaces one binding value in a transport.
pub(super) fn replace_binding(
    transport: &McpTransport,
    name: &str,
    value: &EnvValue,
) -> AppResult<McpTransport> {
    match transport {
        McpTransport::Stdio { command, args, env } => Ok(McpTransport::Stdio {
            command: command.clone(),
            args: args.clone(),
            env: replace_list(env, name, value, false)?,
        }),
        McpTransport::Http { url, headers } => Ok(McpTransport::Http {
            url: url.clone(),
            headers: replace_list(headers, name, value, true)?,
        }),
    }
}

fn replace_list(
    bindings: &[EnvBinding],
    name: &str,
    value: &EnvValue,
    headers: bool,
) -> AppResult<Vec<EnvBinding>> {
    bindings
        .iter()
        .map(|binding| {
            let next = if binding.name() == name {
                value.clone()
            } else {
                binding.value().clone()
            };
            if headers {
                EnvBinding::header(binding.name(), next)
            } else {
                EnvBinding::env(binding.name(), next)
            }
            .map_err(AppError::from)
        })
        .collect()
}
