//! Resolve stored and repo MCP servers into launch transports.

use super::launch::{LaunchMcpServer, LaunchServers, LaunchTransport};
use super::parse::bindings_of;
use super::service::ToolingService;
use crate::AppResult;
use kas_domain::{EnvBinding, EnvValue, McpServerName, McpTransport, ProjectId, RoleName};
use std::collections::{BTreeMap, HashSet};

impl ToolingService {
    pub(super) async fn collect_launch(
        &self,
        project: ProjectId,
        role: &RoleName,
        stored: Vec<kas_domain::McpServerConfig>,
        repo_items: Vec<super::repo::RepoServer>,
    ) -> AppResult<LaunchServers> {
        let mut seen = HashSet::new();
        let mut out = LaunchServers {
            servers: Vec::new(),
            skipped: Vec::new(),
        };
        for server in stored {
            seen.insert(server.name().clone());
            if server.enabled() && server.roles().matches(role) {
                self.push_launch(project, server.name(), server.transport(), &mut out)
                    .await?;
            }
        }
        for item in repo_items {
            let name = item.parsed.input.name().clone();
            if name.as_str() == crate::ports::OWN_MCP_SERVER {
                if seen.insert(name.clone()) {
                    out.skipped.push((
                        name.to_string(),
                        "reserved name `kas` collides with the KAS MCP server".into(),
                    ));
                }
                continue;
            }
            if seen.insert(name.clone()) && item.parsed.input.roles().matches(role) {
                self.push_launch(project, &name, item.parsed.input.transport(), &mut out)
                    .await?;
            }
        }
        Ok(out)
    }

    async fn push_launch(
        &self,
        project: ProjectId,
        name: &McpServerName,
        transport: &McpTransport,
        out: &mut LaunchServers,
    ) -> AppResult<()> {
        match self.resolve_transport(project, transport).await? {
            Ok(resolved) => out.servers.push(LaunchMcpServer {
                name: name.clone(),
                transport: resolved,
            }),
            Err(reason) => out.skipped.push((name.to_string(), reason)),
        }
        Ok(())
    }

    async fn resolve_transport(
        &self,
        project: ProjectId,
        transport: &McpTransport,
    ) -> AppResult<Result<LaunchTransport, String>> {
        let values = match self
            .resolve_bindings(project, bindings_of(transport))
            .await?
        {
            Ok(values) => values,
            Err(reason) => return Ok(Err(reason)),
        };
        Ok(Ok(match transport {
            McpTransport::Stdio { command, args, .. } => LaunchTransport::Stdio {
                command: command.clone(),
                args: args.clone(),
                env: values,
            },
            McpTransport::Http { url, .. } => LaunchTransport::Http {
                url: url.clone(),
                headers: values,
            },
        }))
    }

    async fn resolve_bindings(
        &self,
        project: ProjectId,
        bindings: &[EnvBinding],
    ) -> AppResult<Result<BTreeMap<String, String>, String>> {
        let mut values = BTreeMap::new();
        for binding in bindings {
            match self.resolve_one(project, binding).await? {
                Ok(value) => {
                    values.insert(binding.name().to_owned(), value);
                }
                Err(reason) => return Ok(Err(reason)),
            }
        }
        Ok(Ok(values))
    }

    async fn resolve_one(
        &self,
        project: ProjectId,
        binding: &EnvBinding,
    ) -> AppResult<Result<String, String>> {
        match binding.value() {
            EnvValue::Plain { value } => Ok(Ok(value.clone())),
            EnvValue::Secret { id } => match self.secrets.resolve_value(project, *id).await? {
                Some(secret) => Ok(Ok(secret.expose().to_owned())),
                None => Ok(Err(format!("missing secret for `{}`", binding.name()))),
            },
        }
    }
}
