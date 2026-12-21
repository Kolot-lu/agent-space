//! MCP server transport, source and stored config.

use super::env::{BindingKind, EnvBinding, validate_bindings};
use super::names::McpServerName;
use super::roles::RoleFilter;
use crate::{DomainError, McpServerId, ProjectId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// How the daemon talks to an MCP server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum McpTransport {
    /// Local process over stdio.
    Stdio {
        /// Executable to run.
        command: String,
        /// Arguments after the command.
        args: Vec<String>,
        /// Environment bindings.
        env: Vec<EnvBinding>,
    },
    /// Remote HTTP MCP endpoint.
    Http {
        /// `http` or `https` URL.
        url: String,
        /// Header bindings.
        headers: Vec<EnvBinding>,
    },
}

impl McpTransport {
    /// Checks command, URL and env/header bindings.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when a field fails the contract rules.
    pub fn validate(&self) -> Result<(), DomainError> {
        match self {
            Self::Stdio { command, env, .. } => {
                if command.trim().is_empty() {
                    return Err(DomainError::Invalid {
                        field: "command",
                        reason: "must not be empty",
                    });
                }
                validate_bindings(BindingKind::Env, env)
            }
            Self::Http { url, headers } => {
                validate_http_url(url)?;
                validate_bindings(BindingKind::Header, headers)
            }
        }
    }
}

/// Where a stored MCP server config came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolSource {
    /// Added by the user or an approved changeset.
    User,
    /// Instantiated from the built-in catalog.
    Catalog {
        /// Catalog entry id.
        entry: String,
    },
    /// Read from a repository MCP file. Never written back.
    Repo {
        /// Path of the repo file.
        path: String,
    },
}

/// Fields needed to add an MCP server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerInput {
    name: McpServerName,
    transport: McpTransport,
    roles: RoleFilter,
}

impl McpServerInput {
    /// Validates name, transport and roles.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when a field fails the contract rules.
    pub fn new(
        name: McpServerName,
        transport: McpTransport,
        roles: RoleFilter,
    ) -> Result<Self, DomainError> {
        transport.validate()?;
        let roles = RoleFilter::new(roles)?;
        Ok(Self {
            name,
            transport,
            roles,
        })
    }

    /// Server name.
    #[must_use]
    pub fn name(&self) -> &McpServerName {
        &self.name
    }

    /// Transport.
    #[must_use]
    pub fn transport(&self) -> &McpTransport {
        &self.transport
    }

    /// Role filter.
    #[must_use]
    pub fn roles(&self) -> &RoleFilter {
        &self.roles
    }
}

/// Stored MCP server of one project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerConfig {
    id: McpServerId,
    project: ProjectId,
    #[serde(flatten)]
    input: McpServerInput,
    enabled: bool,
    source: ToolSource,
    created_at: OffsetDateTime,
}

impl McpServerConfig {
    /// Builds a config after validating the input transport and roles.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when a field fails the contract rules.
    pub fn new(
        id: McpServerId,
        project: ProjectId,
        input: McpServerInput,
        enabled: bool,
        source: ToolSource,
        created_at: OffsetDateTime,
    ) -> Result<Self, DomainError> {
        let input = McpServerInput::new(input.name, input.transport, input.roles)?;
        Ok(Self {
            id,
            project,
            input,
            enabled,
            source,
            created_at,
        })
    }

    /// Server id.
    #[must_use]
    pub const fn id(&self) -> McpServerId {
        self.id
    }

    /// Owning project.
    #[must_use]
    pub const fn project(&self) -> ProjectId {
        self.project
    }

    /// Server name, unique in the project.
    #[must_use]
    pub fn name(&self) -> &McpServerName {
        self.input.name()
    }

    /// Transport.
    #[must_use]
    pub fn transport(&self) -> &McpTransport {
        self.input.transport()
    }

    /// Role filter.
    #[must_use]
    pub fn roles(&self) -> &RoleFilter {
        self.input.roles()
    }

    /// Whether the server is offered at launch.
    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    /// How the config was added.
    #[must_use]
    pub fn source(&self) -> &ToolSource {
        &self.source
    }

    /// When the config was created.
    #[must_use]
    pub const fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }
}

fn validate_http_url(url: &str) -> Result<(), DomainError> {
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Ok(());
    }
    Err(DomainError::Invalid {
        field: "url",
        reason: "must be an http(s) URL",
    })
}
