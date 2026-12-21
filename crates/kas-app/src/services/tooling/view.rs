//! Listing views: env names and secret names, never values.

use kas_domain::{McpServerName, McpTransport, RoleFilter, SkillName, SkillSource, ToolSource};
use std::path::PathBuf;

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
    /// Expected vault name when a stored secret binding cannot be resolved.
    pub missing_secret_name: Option<String>,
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

/// One listed skill. Global rows have `global == true`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillView {
    /// Skill name.
    pub name: SkillName,
    /// Short description from `SKILL.md`.
    pub description: String,
    /// Role filter.
    pub roles: RoleFilter,
    /// Whether launch offers the skill.
    pub enabled: bool,
    /// Source the files were imported from.
    pub source: SkillSource,
    /// True when the skill lives in the global library.
    pub global: bool,
}

/// Skill offered at launch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchSkillRef {
    /// Skill name.
    pub name: SkillName,
    /// Short description.
    pub description: String,
    /// Library directory of the copied files.
    pub dir: PathBuf,
}

impl TransportView {
    /// Env or header bindings of this transport.
    #[must_use]
    pub fn bindings(&self) -> &[EnvBindingView] {
        match self {
            Self::Stdio { env, .. } => env,
            Self::Http { headers, .. } => headers,
        }
    }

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
