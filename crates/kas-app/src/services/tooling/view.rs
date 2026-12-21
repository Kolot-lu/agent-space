//! Listing views: env names and secret names, never values.

use kas_domain::{McpServerName, McpTransport, RoleFilter, ToolSource};

/// One env or header binding as the UI and agents may see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvBindingView {
    /// Env or header name.
    pub name: String,
    /// Vault secret name when the binding is a secret. `None` for a plain flag.
    pub secret_name: Option<String>,
}

/// One listed MCP server. Repo entries are read-only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerView {
    /// Server name.
    pub name: McpServerName,
    /// Transport kind and non-secret fields. Bindings carry names only.
    pub transport: TransportView,
    /// Role filter.
    pub roles: RoleFilter,
    /// Whether launch offers the server. Repo entries are treated as enabled.
    pub enabled: bool,
    /// Stored source, or the repo path.
    pub source: ToolSource,
}

/// Transport fields without secret values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportView {
    /// Local process.
    Stdio {
        /// Executable.
        command: String,
        /// Arguments.
        args: Vec<String>,
        /// Env names.
        env: Vec<EnvBindingView>,
    },
    /// Remote HTTP endpoint.
    Http {
        /// URL.
        url: String,
        /// Header names.
        headers: Vec<EnvBindingView>,
    },
}

impl TransportView {
    /// Builds a view from a domain transport and resolved secret names.
    #[must_use]
    pub fn from_transport(transport: &McpTransport, names: &[EnvBindingView]) -> Self {
        match transport {
            McpTransport::Stdio { command, args, .. } => Self::Stdio {
                command: command.clone(),
                args: args.clone(),
                env: names.to_vec(),
            },
            McpTransport::Http { url, .. } => Self::Http {
                url: url.clone(),
                headers: names.to_vec(),
            },
        }
    }
}
